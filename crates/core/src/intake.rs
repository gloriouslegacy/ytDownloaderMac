//! 입력 텍스트 → URL 목록·무효·중복 (F3).

use std::collections::HashSet;

use crate::format::Format;

/// 한 번에 해석하는 최대 줄 수(빈 줄 제외). 넘는 줄은 `unprocessed` 로 그대로 돌려준다.
pub const MAX_LINES: usize = 10_000;
/// 한 줄 최대 바이트. 넘으면 무효 줄.
pub const MAX_LINE_BYTES: usize = 8_192;

/// `parse` 결과.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Intake {
    /// 큐 끝에 추가할 URL(입력 순서, 중복 제거).
    pub urls: Vec<String>,
    /// URL 이 아닌 줄의 원문(입력창에 남긴다).
    pub invalid: Vec<String>,
    /// 큐에 이미 있거나 입력 안에서 반복돼 건너뛴 줄 수.
    pub duplicates: usize,
    /// `MAX_LINES` 를 넘어 해석하지 않은 줄의 원문(입력창에 남긴다).
    pub unprocessed: Vec<String>,
}

/// 입력창 텍스트를 줄 단위로 해석한다. `existing` 은 대기·진행 중 항목의 (URL, 포맷).
/// 같은 URL = 앞뒤 공백 제거 후 문자열 일치, 같은 포맷일 때만 중복이다.
pub fn parse<'a>(
    text: &str,
    format: Format,
    existing: impl IntoIterator<Item = (&'a str, Format)>,
) -> Intake {
    let mut seen: HashSet<&str> = existing
        .into_iter()
        .filter(|(_, f)| *f == format)
        .map(|(url, _)| url.trim())
        .collect();
    let mut out = Intake::default();
    let mut lines = text.split(['\r', '\n']).filter(|l| !l.trim().is_empty());
    for raw in lines.by_ref().take(MAX_LINES) {
        let line = raw.trim();
        if !is_valid(line) {
            out.invalid.push(raw.to_string());
        } else if seen.insert(line) {
            out.urls.push(line.to_string());
        } else {
            out.duplicates += 1;
        }
    }
    out.unprocessed = lines.map(str::to_string).collect();
    out
}

/// http/https 스킴(대소문자 무시)이고 뒤에 내용이 있으며 공백·제어문자가 없는 줄.
fn is_valid(line: &str) -> bool {
    let rest = ["http://", "https://"].iter().find_map(|scheme| {
        line.get(..scheme.len())
            .filter(|head| head.eq_ignore_ascii_case(scheme))
            .map(|_| &line[scheme.len()..])
    });
    line.len() <= MAX_LINE_BYTES
        && rest.is_some_and(|r| !r.is_empty())
        && !line.chars().any(|c| c.is_control() || c.is_whitespace())
}
