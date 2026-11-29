//! 도구 소스 표·Location 파서·체크섬 파일 파서·24시간 판정 (F1·F2, docs/design/tools-provisioning.md).

use crate::dto::{ToolId, UnixMillis};

const GITHUB: &str = "https://github.com";
const RIEDL: &str = "https://ffmpeg.martin-riedl.de";
const DAY_MS: UnixMillis = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    Arm64,
    X86_64,
}

/// 소스 표 키(V3). Linux 행은 개발용(설계 승인 2026-11-30).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    pub os: Os,
    pub arch: Arch,
}

/// 최신 버전을 리다이렉트로 알려 주는 배포처.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolSource {
    /// `github.com/<repo>/releases/latest/download/<asset>` → 302 `.../releases/download/<tag>/<asset>`.
    /// 체크섬은 같은 태그 폴더의 `checksum_asset`.
    GithubLatest {
        repo: &'static str,
        asset: &'static str,
        checksum_asset: &'static str,
    },
    /// `ffmpeg.martin-riedl.de/redirect/latest/<os>/<arch>/release/<asset>` →
    /// 307 `/download/<os>/<arch>/<빌드ID>_<버전>/<asset>`. 체크섬은 최종 URL + `.sha256`.
    RiedlLatest {
        os: &'static str,
        arch: &'static str,
        asset: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    pub tool: ToolId,
    pub source: ToolSource,
    /// zip 이면 true — 해제 때 `exe_name` 멤버 하나만 꺼낸다.
    pub archived: bool,
    /// `bin/` 안 실행 파일 이름(zip 멤버 이름도 같다).
    pub exe_name: &'static str,
}

/// 리다이렉트 해석 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub version: String,
    pub url: String,
    pub checksum_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unexpected redirect location: {location}")]
pub struct LocationError {
    pub location: String,
}

/// 플랫폼별 도구 4종(yt-dlp, ffmpeg, ffprobe, deno) 소스 표.
pub fn sources(platform: Platform) -> [ToolSpec; 4] {
    let (ytdlp, deno, deno_sum, os, arch) = match (platform.os, platform.arch) {
        (Os::MacOs, Arch::Arm64) => (
            "yt-dlp_macos",
            "deno-aarch64-apple-darwin.zip",
            "deno-aarch64-apple-darwin.zip.sha256sum",
            "macos",
            "arm64",
        ),
        (Os::MacOs, Arch::X86_64) => (
            "yt-dlp_macos",
            "deno-x86_64-apple-darwin.zip",
            "deno-x86_64-apple-darwin.zip.sha256sum",
            "macos",
            "amd64",
        ),
        (Os::Linux, Arch::Arm64) => (
            "yt-dlp_linux_aarch64",
            "deno-aarch64-unknown-linux-gnu.zip",
            "deno-aarch64-unknown-linux-gnu.zip.sha256sum",
            "linux",
            "arm64",
        ),
        (Os::Linux, Arch::X86_64) => (
            "yt-dlp_linux",
            "deno-x86_64-unknown-linux-gnu.zip",
            "deno-x86_64-unknown-linux-gnu.zip.sha256sum",
            "linux",
            "amd64",
        ),
    };
    let riedl = |asset| ToolSource::RiedlLatest { os, arch, asset };
    [
        ToolSpec {
            tool: ToolId::YtDlp,
            source: ToolSource::GithubLatest {
                repo: "yt-dlp/yt-dlp",
                asset: ytdlp,
                checksum_asset: "SHA2-256SUMS",
            },
            archived: false,
            exe_name: "yt-dlp",
        },
        ToolSpec {
            tool: ToolId::Ffmpeg,
            source: riedl("ffmpeg.zip"),
            archived: true,
            exe_name: "ffmpeg",
        },
        ToolSpec {
            tool: ToolId::Ffprobe,
            source: riedl("ffprobe.zip"),
            archived: true,
            exe_name: "ffprobe",
        },
        ToolSpec {
            tool: ToolId::Deno,
            source: ToolSource::GithubLatest {
                repo: "denoland/deno",
                asset: deno,
                checksum_asset: deno_sum,
            },
            archived: true,
            exe_name: "deno",
        },
    ]
}

impl ToolSource {
    /// 받을 파일 이름(체크섬 파일 안 줄을 찾는 이름).
    pub fn asset(&self) -> &'static str {
        match self {
            Self::GithubLatest { asset, .. } | Self::RiedlLatest { asset, .. } => asset,
        }
    }

    /// 리다이렉트를 받을 "최신" URL.
    pub fn latest_url(&self) -> String {
        match self {
            Self::GithubLatest { repo, asset, .. } => {
                format!("{GITHUB}/{repo}/releases/latest/download/{asset}")
            }
            Self::RiedlLatest { os, arch, asset } => {
                format!("{RIEDL}/redirect/latest/{os}/{arch}/release/{asset}")
            }
        }
    }

    /// 리다이렉트 `Location`(절대 URL 또는 `/` 로 시작하는 경로) → 버전·최종 URL·체크섬 URL.
    /// 호스트·경로 모양·자산 이름이 표와 다르면 오류(다른 곳으로 보내는 응답은 따르지 않는다).
    pub fn resolve(&self, location: &str) -> Result<Resolved, LocationError> {
        let err = || LocationError {
            location: location.to_owned(),
        };
        match self {
            Self::GithubLatest {
                repo,
                asset,
                checksum_asset,
            } => {
                let path = format!("/{repo}/releases/download/");
                let tag = dir_segment(location, GITHUB, &path, asset).ok_or_else(err)?;
                let dir = format!("{GITHUB}{path}{tag}");
                Ok(Resolved {
                    version: tag.to_owned(),
                    url: format!("{dir}/{asset}"),
                    checksum_url: format!("{dir}/{checksum_asset}"),
                })
            }
            Self::RiedlLatest { os, arch, asset } => {
                let path = format!("/download/{os}/{arch}/");
                let dir = dir_segment(location, RIEDL, &path, asset).ok_or_else(err)?;
                let (_build, version) = dir
                    .split_once('_')
                    .filter(|(build, version)| !build.is_empty() && !version.is_empty())
                    .ok_or_else(err)?;
                let url = format!("{RIEDL}{path}{dir}/{asset}");
                Ok(Resolved {
                    version: version.to_owned(),
                    checksum_url: format!("{url}.sha256"),
                    url,
                })
            }
        }
    }
}

/// `location` 이 `[host]<path><seg>/<asset>` 정확히 이 모양이면 `seg`.
fn dir_segment<'a>(location: &'a str, host: &str, path: &str, asset: &str) -> Option<&'a str> {
    let rest = location
        .strip_prefix(host)
        .unwrap_or(location)
        .strip_prefix(path)?;
    let (seg, tail) = rest.split_once('/')?;
    let valid = seg.starts_with(|c: char| c.is_ascii_alphanumeric())
        && seg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c));
    (valid && tail == asset).then_some(seg)
}

/// 마지막 확인 후 24시간 이상 지났거나 기록이 없거나 시계가 역행했으면(`last > now`) true.
pub fn due_for_check(last: Option<UnixMillis>, now: UnixMillis) -> bool {
    last.is_none_or(|last| last > now || now.saturating_sub(last) >= DAY_MS)
}

/// 체크섬 파일 본문 → `asset_name` 의 SHA-256(소문자 hex 64자). 형식: `SHA2-256SUMS`(줄마다
/// `<hex>  <파일명>`, 바이너리 표시 `*<파일명>` 허용), `.sha256sum`·`.sha256`(같은 한 줄, 또는 hex 만 한 줄).
/// 일치 줄이 없거나 hex 가 64자 16진수가 아니면 None.
pub fn parse_checksum(text: &str, asset_name: &str) -> Option<String> {
    let is_hex = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if let [only] = lines[..]
        && is_hex(only)
    {
        return Some(only.to_ascii_lowercase());
    }
    lines.iter().find_map(|line| {
        let (hex, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim_start();
        let name = name.strip_prefix('*').unwrap_or(name);
        (name == asset_name && is_hex(hex)).then(|| hex.to_ascii_lowercase())
    })
}
