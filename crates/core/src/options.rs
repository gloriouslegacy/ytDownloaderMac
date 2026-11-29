//! ItemOptions — [큐에 추가] 시점의 옵션 스냅샷(F3). 범위 검사는 settings::validate(F9).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::format::{Format, FormatKind};

/// 항목에 고정되는 옵션. 큐에 들어간 뒤에는 바뀌지 않는다(F3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemOptions {
    pub save_dir: PathBuf,
    pub subtitles: SubtitleOptions,
    pub thumbnail: bool,
    pub structured: bool,
    /// 재생목록·채널에서 앞에서 받을 개수, 1~999(F9 범위).
    pub max_n: u16,
    pub single_only: bool,
    // V4: 쿠키·프록시용 `network` 필드를 여기 추가한다(baseline.md D3).
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleOptions {
    pub enabled: bool,
    /// 영문자·하이픈 2~10자(F9 범위).
    pub lang: String,
    pub format: SubtitleFormat,
}

/// 자막 파일 형식. serde 는 `srt`·`vtt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleFormat {
    Srt,
    Vtt,
}

impl ItemOptions {
    /// 포맷에 맞춘 스냅샷: 음원 포맷이면 자막을 끈 채 고정한다(F3 T3.4, F5 자막은 영상만).
    pub fn fixed_for(mut self, format: Format) -> Self {
        if format.kind() == FormatKind::Audio {
            self.subtitles.enabled = false;
        }
        self
    }
}
