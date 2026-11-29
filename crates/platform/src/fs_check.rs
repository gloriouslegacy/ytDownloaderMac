//! 저장 폴더 쓰기 가능 검사(F3·F9, ipc-and-platform.md ⑥). 실제 임시 파일을 만들고 지워서
//! macOS TCC "다운로드 폴더 접근" 질문이 앱 이름으로 뜨게 한다. blocking — 호출자가 spawn_blocking.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// 쓰기 불가 사유. 호출자가 오류 코드 `NotWritable{path}` 로 옮긴다.
#[derive(Debug)]
pub enum WriteCheckError {
    Missing,
    NotDirectory,
    /// 메타데이터 조회 또는 임시 파일 생성 실패(TCC 거부면 EPERM).
    NotWritable(io::Error),
}

pub fn check_writable(dir: &Path) -> Result<(), WriteCheckError> {
    let meta = fs::metadata(dir).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => WriteCheckError::Missing,
        _ => WriteCheckError::NotWritable(e),
    })?;
    if !meta.is_dir() {
        return Err(WriteCheckError::NotDirectory);
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let probe = dir.join(format!(".ytd-write-check-{}-{nanos}", std::process::id()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .map_err(WriteCheckError::NotWritable)?;
    if let Err(e) = fs::remove_file(&probe) {
        // 쓰기는 됐으므로 판정은 성공, 남은 임시 파일만 알린다.
        tracing::warn!(op = "fs-check", path = %probe.display(), error = %e, "probe file left behind");
    }
    tracing::debug!(op = "fs-check", path = %dir.display(), result = "writable");
    Ok(())
}
