//! FakeFs: 메모리 경로 집합(파일 → 바이트, 폴더 집합). `fail(op, path, kind)` 로 메서드 이름·첫 경로별 실패 주입.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use async_trait::async_trait;
use ytd_core::ports::{Fs, FsError, FsErrorKind};

use super::lock;

#[derive(Default)]
pub struct FakeFs {
    state: Mutex<FsState>,
}

#[derive(Default)]
struct FsState {
    files: HashMap<PathBuf, Vec<u8>>,
    dirs: HashSet<PathBuf>,
    executable: HashSet<PathBuf>,
    unquarantined: HashSet<PathBuf>,
    failures: HashMap<(&'static str, PathBuf), FsErrorKind>,
    calls: Vec<(&'static str, PathBuf)>,
}

impl FakeFs {
    /// 파일을 만들고 상위 폴더도 만든다.
    pub fn put_file(&self, path: &Path, bytes: &[u8]) {
        let mut st = lock(&self.state);
        add_ancestors(&mut st.dirs, path.parent());
        st.files.insert(path.into(), bytes.to_vec());
    }

    pub fn put_dir(&self, path: &Path) {
        add_ancestors(&mut lock(&self.state).dirs, Some(path));
    }

    pub fn read(&self, path: &Path) -> Option<Vec<u8>> {
        lock(&self.state).files.get(path).cloned()
    }

    pub fn is_executable(&self, path: &Path) -> bool {
        lock(&self.state).executable.contains(path)
    }

    pub fn is_unquarantined(&self, path: &Path) -> bool {
        lock(&self.state).unquarantined.contains(path)
    }

    /// `op`(Fs 메서드 이름)가 첫 인자 `path` 에 대해 `kind` 로 실패한다.
    pub fn fail(&self, op: &'static str, path: &Path, kind: FsErrorKind) {
        lock(&self.state).failures.insert((op, path.into()), kind);
    }

    /// (메서드 이름, 첫 경로) 호출 순서.
    pub fn calls(&self) -> Vec<(&'static str, PathBuf)> {
        lock(&self.state).calls.clone()
    }

    /// 호출을 기록하고 주입된 실패면 Err, 아니면 상태 잠금을 돌려준다.
    fn enter(&self, op: &'static str, path: &Path) -> Result<MutexGuard<'_, FsState>, FsError> {
        let mut st = lock(&self.state);
        st.calls.push((op, path.into()));
        match st.failures.get(&(op, path.to_path_buf())) {
            Some(kind) => Err(fs_err(*kind, path)),
            None => Ok(st),
        }
    }

    /// `enter` + 파일이 없으면 Missing.
    fn file_op(&self, op: &'static str, path: &Path) -> Result<MutexGuard<'_, FsState>, FsError> {
        let st = self.enter(op, path)?;
        if st.files.contains_key(path) {
            Ok(st)
        } else {
            Err(fs_err(FsErrorKind::Missing, path))
        }
    }
}

#[async_trait]
impl Fs for FakeFs {
    async fn create_dir_all(&self, path: &Path) -> Result<(), FsError> {
        add_ancestors(&mut self.enter("create_dir_all", path)?.dirs, Some(path));
        Ok(())
    }

    async fn remove_dir_all(&self, path: &Path) -> Result<(), FsError> {
        let mut st = self.enter("remove_dir_all", path)?;
        st.files.retain(|p, _| !p.starts_with(path));
        st.dirs.retain(|p| !p.starts_with(path));
        st.executable.retain(|p| !p.starts_with(path));
        Ok(())
    }

    /// 파일이든 폴더(하위 전체)든 옮기고 대상이 있으면 덮어쓴다.
    async fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError> {
        let mut st = self.enter("rename", from)?;
        if !st.files.contains_key(from) && !st.dirs.contains(from) {
            return Err(fs_err(FsErrorKind::Missing, from));
        }
        st.executable.remove(to);
        let mv = |p: PathBuf| match p.strip_prefix(from) {
            Ok(rest) if rest.as_os_str().is_empty() => to.to_path_buf(),
            Ok(rest) => to.join(rest),
            Err(_) => p,
        };
        st.files = st.files.drain().map(|(p, b)| (mv(p), b)).collect();
        st.dirs = st.dirs.drain().map(mv).collect();
        st.executable = st.executable.drain().map(mv).collect();
        Ok(())
    }

    async fn set_executable(&self, path: &Path) -> Result<(), FsError> {
        let mut st = self.file_op("set_executable", path)?;
        st.executable.insert(path.into());
        Ok(())
    }

    async fn remove_quarantine(&self, path: &Path) -> Result<(), FsError> {
        let mut st = self.file_op("remove_quarantine", path)?;
        st.unquarantined.insert(path.into());
        Ok(())
    }

    async fn sha256_file(&self, path: &Path) -> Result<String, FsError> {
        let st = self.file_op("sha256_file", path)?;
        Ok(fake_sha256(&st.files[path]))
    }

    /// 멤버 이름은 보지 않고 zip 의 바이트를 그대로 `dest` 에 0755 로 둔다.
    async fn unzip_single(&self, zip: &Path, _exe_name: &str, dest: &Path) -> Result<(), FsError> {
        let mut st = self.file_op("unzip_single", zip)?;
        let bytes = st.files[zip].clone();
        st.files.insert(dest.into(), bytes);
        st.executable.insert(dest.into());
        Ok(())
    }

    async fn check_writable(&self, dir: &Path) -> Result<(), FsError> {
        let st = self.enter("check_writable", dir)?;
        if st.dirs.contains(dir) {
            Ok(())
        } else if st.files.contains_key(dir) {
            Err(fs_err(FsErrorKind::NotDirectory, dir))
        } else {
            Err(fs_err(FsErrorKind::Missing, dir))
        }
    }

    async fn exists(&self, path: &Path) -> Result<bool, FsError> {
        let st = self.enter("exists", path)?;
        Ok(st.files.contains_key(path) || st.dirs.contains(path))
    }
}

/// `FakeFs::sha256_file` 이 돌려주는 값: 바이트의 FNV-1a 64 를 4번 이은 소문자 hex 64자.
/// 체크섬 파일 본문을 만들 때 쓴다.
pub fn fake_sha256(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{h:016x}").repeat(4)
}

fn add_ancestors(dirs: &mut HashSet<PathBuf>, path: Option<&Path>) {
    for p in path.into_iter().flat_map(Path::ancestors) {
        dirs.insert(p.into());
    }
}

fn fs_err(kind: FsErrorKind, path: &Path) -> FsError {
    FsError {
        kind,
        path: path.into(),
        message: "injected".into(),
    }
}
