//! Format 7종·화질 표기 (F5, V1). 새 포맷 = 이 파일 + args.rs 표 + i18n.

use serde::{Deserialize, Serialize};

/// 다운로드 포맷. serde 는 camelCase(`best`·`p1080`·…·`audioOriginal`·`flac`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    #[default]
    Best,
    P1080,
    P720,
    P480,
    Mp3,
    AudioOriginal,
    Flac,
}

/// 영상/음원 구분. serde 는 `video`·`audio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatKind {
    Video,
    Audio,
}

impl Format {
    /// UI 목록 순서(F3 포맷 칸 순서).
    pub const ALL: [Format; 7] = [
        Format::Best,
        Format::P1080,
        Format::P720,
        Format::P480,
        Format::Mp3,
        Format::AudioOriginal,
        Format::Flac,
    ];

    /// 파일명 `제목 [화질].확장자` 의 화질 표기(F5).
    pub fn quality_tag(self) -> &'static str {
        match self {
            Format::Best => "best",
            Format::P1080 => "1080p",
            Format::P720 => "720p",
            Format::P480 => "480p",
            Format::Mp3 => "mp3",
            Format::AudioOriginal => "audio",
            Format::Flac => "flac",
        }
    }

    pub fn kind(self) -> FormatKind {
        match self {
            Format::Best | Format::P1080 | Format::P720 | Format::P480 => FormatKind::Video,
            Format::Mp3 | Format::AudioOriginal | Format::Flac => FormatKind::Audio,
        }
    }
}
