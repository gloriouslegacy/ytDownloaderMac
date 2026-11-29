//! 받은 도구 파일의 `com.apple.quarantine` xattr 제거(F1 상태 변화, tools-provisioning.md 4단계).
//! macOS 만 실제로 지우고 다른 OS 는 아무것도 하지 않는다. 셸(`xattr -d`) 대신 libc 직접 호출.

use std::io;
use std::path::Path;

/// 속성이 없으면 성공으로 본다. 실패 오류 메시지에 대상 경로를 붙인다.
#[cfg(target_os = "macos")]
pub fn remove_quarantine(path: &Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    // SAFETY: 두 포인터 모두 이 호출 동안 살아 있는 NUL 종료 문자열이다.
    let rc = unsafe { libc::removexattr(c_path.as_ptr(), c"com.apple.quarantine".as_ptr(), 0) };
    if rc == 0 {
        tracing::debug!(op = "quarantine", path = %path.display(), result = "removed");
        return Ok(());
    }
    let err = io::Error::last_os_error();
    if err.raw_os_error() == Some(libc::ENOATTR) {
        tracing::debug!(op = "quarantine", path = %path.display(), result = "absent");
        return Ok(());
    }
    Err(io::Error::new(
        err.kind(),
        format!("removexattr com.apple.quarantine {}: {err}", path.display()),
    ))
}

/// macOS 가 아니면 quarantine 이 없으므로 no-op.
#[cfg(not(target_os = "macos"))]
pub fn remove_quarantine(_path: &Path) -> io::Result<()> {
    Ok(())
}
