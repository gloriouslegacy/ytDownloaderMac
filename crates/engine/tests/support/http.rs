//! FakeHttp: URL → 응답 표. 표에 없는 URL 은 404, `fail` 로 정한 URL 은 메서드 불문 그 오류.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use ytd_core::ports::{ByteProgress, Http, HttpError};

use super::{FakeFs, lock};

pub struct FakeHttp {
    fs: Arc<FakeFs>,
    redirects: Mutex<HashMap<String, String>>,
    texts: Mutex<HashMap<String, String>>,
    files: Mutex<HashMap<String, Vec<u8>>>,
    errors: Mutex<HashMap<String, HttpError>>,
    requests: Mutex<Vec<String>>,
}

impl FakeHttp {
    /// download 받은 바이트는 `fs` 의 dest 파일이 된다.
    pub fn new(fs: Arc<FakeFs>) -> Self {
        Self {
            fs,
            redirects: Mutex::default(),
            texts: Mutex::default(),
            files: Mutex::default(),
            errors: Mutex::default(),
            requests: Mutex::default(),
        }
    }

    /// `resolve_redirect(url)` 이 돌려줄 Location.
    pub fn redirect(&self, url: &str, location: &str) {
        lock(&self.redirects).insert(url.into(), location.into());
    }

    pub fn text(&self, url: &str, body: &str) {
        lock(&self.texts).insert(url.into(), body.into());
    }

    pub fn file(&self, url: &str, bytes: &[u8]) {
        lock(&self.files).insert(url.into(), bytes.to_vec());
    }

    pub fn fail(&self, url: &str, err: HttpError) {
        lock(&self.errors).insert(url.into(), err);
    }

    /// 요청된 URL(호출 순, 메서드 불문).
    pub fn requests(&self) -> Vec<String> {
        lock(&self.requests).clone()
    }

    fn reply<T: Clone>(
        &self,
        url: &str,
        table: &Mutex<HashMap<String, T>>,
    ) -> Result<T, HttpError> {
        lock(&self.requests).push(url.into());
        if let Some(err) = lock(&self.errors).get(url) {
            return Err(clone_err(err));
        }
        lock(table).get(url).cloned().ok_or(HttpError::Status {
            url: url.into(),
            status: 404,
        })
    }
}

#[async_trait]
impl Http for FakeHttp {
    async fn resolve_redirect(&self, url: &str) -> Result<String, HttpError> {
        self.reply(url, &self.redirects)
    }

    async fn get_text(&self, url: &str) -> Result<String, HttpError> {
        self.reply(url, &self.texts)
    }

    async fn download(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &ByteProgress<'_>,
    ) -> Result<u64, HttpError> {
        let bytes = self.reply(url, &self.files)?;
        let len = bytes.len() as u64;
        on_progress(len, Some(len));
        self.fs.put_file(dest, &bytes);
        Ok(len)
    }
}

/// HttpError 는 Clone 이 아니라 같은 URL 을 여러 번 실패시키려고 복제한다.
fn clone_err(err: &HttpError) -> HttpError {
    match err {
        HttpError::Network { url, message } => HttpError::Network {
            url: url.clone(),
            message: message.clone(),
        },
        HttpError::Timeout { url } => HttpError::Timeout { url: url.clone() },
        HttpError::Status { url, status } => HttpError::Status {
            url: url.clone(),
            status: *status,
        },
        HttpError::Io { path, message } => HttpError::Io {
            path: path.clone(),
            message: message.clone(),
        },
        HttpError::Invalid { url, message } => HttpError::Invalid {
            url: url.clone(),
            message: message.clone(),
        },
    }
}
