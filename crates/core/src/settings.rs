//! 설정 모델·범위 검사·키 단위 기본값 (F9). 파일 손상(.bak)·`schema` 래핑·쓰기 가능 검사는
//! 호출자(engine settings_service·Store) 몫이고, 여기서는 파싱된 `Value` 부터 다룬다.

use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::dto::UnixMillis;
use crate::format::Format;
use crate::options::{SubtitleFormat, SubtitleOptions};

/// 화면 언어(F10). serde 는 `ko`·`en`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Ko,
    En,
}

/// 테마(F11). serde 는 `system`·`light`·`dark`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// `settings.json` 본문·`settings:changed` 페이로드(F9 키 전부). serde 는 camelCase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub save_dir: PathBuf,
    pub default_format: Format,
    pub subtitles: SubtitleOptions,
    pub thumbnail: bool,
    pub structured: bool,
    /// 1~999.
    pub max_n: u16,
    pub single_only: bool,
    pub language: Language,
    pub theme: Theme,
    pub notify: bool,
    /// yt-dlp 마지막 업데이트 확인 시각(F2 24h 판정). 없음 = 확인한 적 없음.
    pub ytdlp_checked_at: Option<UnixMillis>,
}

/// 저장 거부 사유 코드. `key` 는 JSON 키(중첩은 `subtitles.lang`), 문구는 TS 가 번역.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsError {
    /// 숫자 범위 밖(최대 N 1~999).
    OutOfRange { key: &'static str },
    /// 형식 불일치(자막 언어 영문자·하이픈 2~10자).
    Invalid { key: &'static str },
}

impl Settings {
    /// F9 기본값. `~/Downloads` 는 core 가 알 수 없어 호출자가 넘긴다(baseline 앱 데이터 경로).
    pub fn defaults(download_dir: PathBuf) -> Self {
        Settings {
            save_dir: download_dir,
            default_format: Format::Best,
            subtitles: SubtitleOptions {
                enabled: false,
                lang: "ko".into(),
                format: SubtitleFormat::Srt,
            },
            thumbnail: false,
            structured: false,
            max_n: 5,
            single_only: false,
            language: Language::Ko,
            theme: Theme::System,
            notify: true,
            ytdlp_checked_at: None,
        }
    }
}

fn max_n_ok(n: &u16) -> bool {
    (1..=999).contains(n)
}

fn lang_ok(lang: &str) -> bool {
    (2..=10).contains(&lang.len()) && lang.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
}

/// 키별 범위·형식 검사. 목록 키(포맷·자막 형식·언어·테마)는 타입이 보장한다.
pub fn validate(settings: &Settings) -> Result<(), SettingsError> {
    if !max_n_ok(&settings.max_n) {
        return Err(SettingsError::OutOfRange { key: "maxN" });
    }
    if !lang_ok(&settings.subtitles.lang) {
        return Err(SettingsError::Invalid {
            key: "subtitles.lang",
        });
    }
    Ok(())
}

fn any<T>(_: &T) -> bool {
    true
}

/// `key` 가 있고 타입·검사를 통과하면 그 값, 아니면 기본값.
fn pick<T: DeserializeOwned>(
    obj: &Map<String, Value>,
    key: &str,
    default: T,
    ok: fn(&T) -> bool,
) -> T {
    obj.get(key)
        .and_then(|v| T::deserialize(v).ok())
        .filter(ok)
        .unwrap_or(default)
}

/// 파싱된 설정 JSON → Settings. 없거나 타입·목록·범위 밖인 키만 `defaults` 값, 나머지는 유지(F9).
/// 객체가 아니면 전부 기본값. 모르는 키(`schema` 등)는 무시한다.
pub fn merge_defaults(value: &Value, defaults: Settings) -> Settings {
    let empty = Map::new();
    let obj = value.as_object().unwrap_or(&empty);
    let subs = obj
        .get("subtitles")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let d = defaults;
    Settings {
        save_dir: pick(obj, "saveDir", d.save_dir, any),
        default_format: pick(obj, "defaultFormat", d.default_format, any),
        subtitles: SubtitleOptions {
            enabled: pick(subs, "enabled", d.subtitles.enabled, any),
            lang: pick(subs, "lang", d.subtitles.lang, |s: &String| lang_ok(s)),
            format: pick(subs, "format", d.subtitles.format, any),
        },
        thumbnail: pick(obj, "thumbnail", d.thumbnail, any),
        structured: pick(obj, "structured", d.structured, any),
        max_n: pick(obj, "maxN", d.max_n, max_n_ok),
        single_only: pick(obj, "singleOnly", d.single_only, any),
        language: pick(obj, "language", d.language, any),
        theme: pick(obj, "theme", d.theme, any),
        notify: pick(obj, "notify", d.notify, any),
        ytdlp_checked_at: pick(obj, "ytdlpCheckedAt", d.ytdlp_checked_at, any),
    }
}
