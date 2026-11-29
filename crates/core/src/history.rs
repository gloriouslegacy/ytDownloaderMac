//! 기록 항목·500 상한 (F7). 파일 읽기·손상(.bak)·삭제는 호출자(engine history_service·Store) 몫.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::dto::UnixMillis;
use crate::format::Format;

/// 기록 최대 개수(F7).
pub const MAX_ENTRIES: usize = 500;

/// 기록 탭 한 행·`history.json` `entries` 원소. serde 는 camelCase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    /// 타임스탬프+순번 문자열(baseline). 호출자가 만든다.
    pub id: String,
    pub title: String,
    pub url: String,
    pub format: Format,
    pub finished_at: UnixMillis,
    /// 결과: 성공 true / 실패 false.
    pub ok: bool,
    /// 저장 경로. 재생목록·채널이면 파일들이 저장된 폴더(파인더에서 보기·없음 판정 기준).
    pub path: PathBuf,
}

/// 최신 기록을 맨 앞에 넣고 500개를 넘으면 가장 오래된 것부터 버린다.
/// 건너뜀 항목은 기록하지 않는다(F7) — 완료·실패만 넘기는 것은 호출자 몫.
pub fn push(entries: &mut Vec<HistoryEntry>, entry: HistoryEntry) {
    entries.insert(0, entry);
    entries.truncate(MAX_ENTRIES);
}
