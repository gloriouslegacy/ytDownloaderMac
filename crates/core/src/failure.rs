//! ERROR 줄 → FailureReason 코드 ①~⑤ (F4). 문구는 만들지 않는다(번역은 ui).

use crate::dto::FailureReason;

/// 보관한 `ERROR:`·`Postprocessing:` 줄 → 실패 사유. 마지막 해당 줄을 F4 표에서 위부터
/// 대소문자 무시 부분 일치로 찾고 첫 일치를 쓴다. 해당 줄이 없으면 마지막 줄을 원문으로 쓴다.
pub fn map<S: AsRef<str>>(lines: &[S]) -> FailureReason {
    let is_error = |l: &&S| {
        let l = l.as_ref().trim();
        l.starts_with("ERROR:") || l.to_ascii_lowercase().contains("postprocessing:")
    };
    let line = lines
        .iter()
        .rfind(is_error)
        .or(lines.last())
        .map_or("", |l| l.as_ref().trim());
    let raw = line
        .strip_prefix("ERROR:")
        .unwrap_or(line)
        .trim()
        .to_string();
    let lower = line.to_ascii_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| lower.contains(n));
    if has(&["private video", "video unavailable"]) {
        FailureReason::Unavailable { raw }
    } else if has(&["sign in to confirm", "age-restricted"]) {
        FailureReason::LoginRequired
    } else if has(&["no space left"]) {
        FailureReason::NoSpace
    } else if has(&["postprocessing", "ffmpeg"]) {
        FailureReason::Postprocess
    } else {
        FailureReason::Raw { text: raw }
    }
}
