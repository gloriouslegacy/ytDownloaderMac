//! 진행 줄·마커 줄 해석 (F6). 출력 프로토콜은 docs/design/process-control.md "출력 프로토콜".
//! 표기 변환(KiB→KB, 초→m:ss)은 TS 몫이라 속도는 원문, ETA 는 초로만 돌려준다.

use crate::args::{FILE_TAG, ITEM_TAG, POST_TAG};
use crate::dto::Stage;

/// 한 줄에서 읽어 낸 진행 정보. 해석 못 하는 줄은 `parse_line` 이 `None`.
#[derive(Debug, Clone, PartialEq)]
pub enum ProgressEvent {
    /// `[download]  42.0% of 50.00MiB at 3.10MiB/s ETA 00:37` — 단계는 다운로드 중.
    Download {
        percent: Option<f64>,
        /// 원문 속도 토큰(예: `3.10MiB/s`).
        speed: Option<String>,
        /// 남은 초. `Unknown`·`--:--` 이면 없음.
        eta: Option<u32>,
    },
    /// 재생목록·채널 n/m. `[ytd-item] 2/5 목록<TAB>제목` 마커 또는 기본 `[download] Downloading item 2 of 5`.
    Item {
        index: Option<u32>,
        count: Option<u32>,
        /// 재생목록·채널 제목. 단일 영상이면 없음.
        playlist_title: Option<String>,
        /// 하위(또는 단일) 영상 제목.
        title: Option<String>,
    },
    /// `[ytd-file] <경로>` 마커 — 옮겨진 최종 파일 경로.
    File { path: String },
    /// `[ytd-post]` 후처리 마커(보조로 `[Merger]` 등 기본 줄) → 단계 전환.
    Stage(Stage),
}

/// 보조: `[ytd-post]` 가 없을 때의 기본 후처리 줄.
const CONVERT_PREFIXES: [&str; 4] = [
    "[Merger]",
    "[ExtractAudio]",
    "[EmbedThumbnail]",
    "[Metadata]",
];
/// `--parse-metadata`·`--replace-in-metadata` 처리기. 다운로드 전에 돌아 변환 단계가 아니다.
const PRE_DOWNLOAD_PP: &str = "MetadataParser";

/// yt-dlp 출력 한 줄 → 진행 정보. 진행과 무관하거나 모양이 다르면 `None`.
pub fn parse_line(line: &str) -> Option<ProgressEvent> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix(ITEM_TAG) {
        return parse_item_marker(rest.trim());
    }
    if let Some(rest) = line.strip_prefix(FILE_TAG) {
        let path = rest.trim();
        return (!path.is_empty()).then(|| ProgressEvent::File {
            path: path.to_string(),
        });
    }
    if let Some(rest) = line.strip_prefix(POST_TAG) {
        // `<status> <postprocessor>`
        return (rest.split_whitespace().last() != Some(PRE_DOWNLOAD_PP))
            .then_some(ProgressEvent::Stage(Stage::Converting));
    }
    if CONVERT_PREFIXES.iter().any(|p| line.starts_with(p)) {
        return Some(ProgressEvent::Stage(Stage::Converting));
    }
    let rest = line.strip_prefix("[download]")?.trim();
    if let Some(n_of_m) = rest.strip_prefix("Downloading item ") {
        let (n, m) = n_of_m.split_once(" of ")?;
        return Some(ProgressEvent::Item {
            index: Some(n.trim().parse().ok()?),
            count: Some(m.trim().parse().ok()?),
            playlist_title: None,
            title: None,
        });
    }
    parse_download(rest)
}

/// `2/5 목록<TAB>제목` — 단일 영상이면 `NA/NA <TAB>제목`. 탭이 없으면 전부 영상 제목.
/// 첫 탭에서 나눠, 영상 제목에 탭이 있어도 재생목록 제목은 그대로다.
fn parse_item_marker(rest: &str) -> Option<ProgressEvent> {
    let (n_of_m, titles) = rest.split_once(' ').unwrap_or((rest, ""));
    let (n, m) = n_of_m.split_once('/')?;
    let (playlist, title) = titles.split_once('\t').unwrap_or(("", titles));
    let non_empty = |s: &str| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    Some(ProgressEvent::Item {
        index: n.parse().ok(),
        count: m.parse().ok(),
        playlist_title: non_empty(playlist),
        title: non_empty(title),
    })
}

/// `[download]` 뒤 토큰 → %·속도·ETA. 셋 다 없으면 `None`.
fn parse_download(rest: &str) -> Option<ProgressEvent> {
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let after = |key: &str| {
        tokens
            .iter()
            .position(|t| *t == key)
            .and_then(|i| tokens.get(i + 1))
    };
    let percent = tokens.first().and_then(|t| parse_percent(t));
    let speed = after("at").filter(|t| is_speed(t)).map(|t| t.to_string());
    let eta = after("ETA").and_then(|t| parse_eta(t));
    if percent.is_none() && speed.is_none() && eta.is_none() {
        return None;
    }
    Some(ProgressEvent::Download {
        percent,
        speed,
        eta,
    })
}

fn parse_percent(token: &str) -> Option<f64> {
    let value: f64 = token.strip_suffix('%')?.parse().ok()?;
    (0.0..=100.0).contains(&value).then_some(value)
}

/// `3.10MiB/s`·`512B/s` 처럼 숫자 + 단위 + `/s`.
fn is_speed(token: &str) -> bool {
    let Some(body) = token.strip_suffix("/s") else {
        return false;
    };
    let split = body
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(body.len());
    let (number, unit) = body.split_at(split);
    number.parse::<f64>().is_ok()
        && !unit.is_empty()
        && unit.chars().all(|c| c.is_ascii_alphabetic())
}

/// `ss`·`mm:ss`·`hh:mm:ss` → 초.
fn parse_eta(token: &str) -> Option<u32> {
    let parts: Vec<&str> = token.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    parts.iter().try_fold(0u32, |acc, part| {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        acc.checked_mul(60)?.checked_add(part.parse().ok()?)
    })
}
