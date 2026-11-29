use ytd_core::dto::ToolId;
use ytd_core::tools::{
    Arch, Os, Platform, Resolved, ToolSource, due_for_check, parse_checksum, sources,
};

const HOUR_MS: i64 = 60 * 60 * 1000;

fn latest_urls(os: Os, arch: Arch) -> Vec<(ToolId, String)> {
    sources(Platform { os, arch })
        .iter()
        .map(|s| (s.tool, s.source.latest_url()))
        .collect()
}

fn source(os: Os, arch: Arch, tool: ToolId) -> ToolSource {
    sources(Platform { os, arch })
        .into_iter()
        .find(|s| s.tool == tool)
        .unwrap()
        .source
}

#[test]
fn t1_3_macos_arm64_urls() {
    assert_eq!(
        latest_urls(Os::MacOs, Arch::Arm64),
        [
            (ToolId::YtDlp, "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos".into()),
            (ToolId::Ffmpeg, "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/release/ffmpeg.zip".into()),
            (ToolId::Ffprobe, "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/release/ffprobe.zip".into()),
            (ToolId::Deno, "https://github.com/denoland/deno/releases/latest/download/deno-aarch64-apple-darwin.zip".into()),
        ]
    );
}

#[test]
fn t1_3_macos_x86_64_urls() {
    assert_eq!(
        latest_urls(Os::MacOs, Arch::X86_64),
        [
            (ToolId::YtDlp, "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos".into()),
            (ToolId::Ffmpeg, "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip".into()),
            (ToolId::Ffprobe, "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffprobe.zip".into()),
            (ToolId::Deno, "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-apple-darwin.zip".into()),
        ]
    );
}

#[test]
fn t1_3_linux_dev_urls() {
    assert_eq!(
        latest_urls(Os::Linux, Arch::X86_64),
        [
            (ToolId::YtDlp, "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux".into()),
            (ToolId::Ffmpeg, "https://ffmpeg.martin-riedl.de/redirect/latest/linux/amd64/release/ffmpeg.zip".into()),
            (ToolId::Ffprobe, "https://ffmpeg.martin-riedl.de/redirect/latest/linux/amd64/release/ffprobe.zip".into()),
            (ToolId::Deno, "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-unknown-linux-gnu.zip".into()),
        ]
    );
    assert_eq!(
        latest_urls(Os::Linux, Arch::Arm64),
        [
            (ToolId::YtDlp, "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux_aarch64".into()),
            (ToolId::Ffmpeg, "https://ffmpeg.martin-riedl.de/redirect/latest/linux/arm64/release/ffmpeg.zip".into()),
            (ToolId::Ffprobe, "https://ffmpeg.martin-riedl.de/redirect/latest/linux/arm64/release/ffprobe.zip".into()),
            (ToolId::Deno, "https://github.com/denoland/deno/releases/latest/download/deno-aarch64-unknown-linux-gnu.zip".into()),
        ]
    );
}

#[test]
fn t1_3_archive_and_exe_names() {
    let specs = sources(Platform {
        os: Os::MacOs,
        arch: Arch::Arm64,
    });
    let got: Vec<_> = specs
        .iter()
        .map(|s| (s.exe_name, s.archived, s.source.asset()))
        .collect();
    assert_eq!(
        got,
        [
            ("yt-dlp", false, "yt-dlp_macos"),
            ("ffmpeg", true, "ffmpeg.zip"),
            ("ffprobe", true, "ffprobe.zip"),
            ("deno", true, "deno-aarch64-apple-darwin.zip"),
        ]
    );
}

#[test]
fn location_github_yt_dlp_uses_sums_file() {
    let src = source(Os::MacOs, Arch::Arm64, ToolId::YtDlp);
    let got = src
        .resolve("https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos")
        .unwrap();
    assert_eq!(
        got,
        Resolved {
            version: "2026.11.23".into(),
            url: "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos"
                .into(),
            checksum_url:
                "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/SHA2-256SUMS".into(),
        }
    );
}

#[test]
fn location_github_deno_relative_uses_sidecar() {
    let src = source(Os::MacOs, Arch::X86_64, ToolId::Deno);
    let got = src
        .resolve("/denoland/deno/releases/download/v2.9.8/deno-x86_64-apple-darwin.zip")
        .unwrap();
    let dir = "https://github.com/denoland/deno/releases/download/v2.9.8";
    assert_eq!(got.version, "v2.9.8");
    assert_eq!(got.url, format!("{dir}/deno-x86_64-apple-darwin.zip"));
    assert_eq!(
        got.checksum_url,
        format!("{dir}/deno-x86_64-apple-darwin.zip.sha256sum")
    );
}

#[test]
fn location_riedl_relative_and_absolute() {
    let src = source(Os::MacOs, Arch::Arm64, ToolId::Ffmpeg);
    let expected = Resolved {
        version: "9.1".into(),
        url: "https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1/ffmpeg.zip".into(),
        checksum_url:
            "https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1/ffmpeg.zip.sha256"
                .into(),
    };
    assert_eq!(
        src.resolve("/download/macos/arm64/1795207104_9.1/ffmpeg.zip")
            .unwrap(),
        expected
    );
    assert_eq!(src.resolve(&expected.url).unwrap(), expected);
}

#[test]
fn location_rejects_unexpected_shapes() {
    let ytdlp = source(Os::MacOs, Arch::Arm64, ToolId::YtDlp);
    for bad in [
        "https://evil.example/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos",
        "https://github.com.evil.example/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos",
        "http://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos",
        "//evil.example/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos",
        "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_linux",
        "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp_macos?x=1",
        "https://github.com/yt-dlp/yt-dlp/releases/download/../yt-dlp_macos",
        "https://github.com/yt-dlp/yt-dlp/releases/download//yt-dlp_macos",
        "https://github.com/yt-dlp/yt-dlp/releases/tag/2026.11.23",
        "",
    ] {
        let err = ytdlp.resolve(bad).unwrap_err();
        assert_eq!(err.location, bad);
    }
    let ffmpeg = source(Os::MacOs, Arch::Arm64, ToolId::Ffmpeg);
    for bad in [
        "/download/macos/arm64/9.1/ffmpeg.zip",
        "/download/macos/arm64/1795207104_/ffmpeg.zip",
        "/download/macos/amd64/1795207104_9.1/ffmpeg.zip",
        "/download/macos/arm64/1795207104_9.1/ffprobe.zip",
    ] {
        assert!(ffmpeg.resolve(bad).is_err(), "{bad}");
    }
}

#[test]
fn t2_2_due_for_check_24h() {
    let now = 1_800_000_000_000;
    assert!(!due_for_check(Some(now - 23 * HOUR_MS), now));
    assert!(due_for_check(Some(now - 25 * HOUR_MS), now));
    assert!(due_for_check(Some(now - 24 * HOUR_MS), now));
    assert!(!due_for_check(Some(now - 24 * HOUR_MS + 1), now));
    assert!(due_for_check(None, now));
}

/// 시계가 뒤로 가 마지막 확인이 미래면 다시 확인한다(baseline.md 추가 결정).
#[test]
fn t2_2_due_for_check_clock_backwards() {
    let now = 1_800_000_000_000;
    assert!(due_for_check(Some(now + 1), now));
    assert!(due_for_check(Some(now + 30 * HOUR_MS), now));
    assert!(!due_for_check(Some(now), now));
}

const HEX_A: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
const HEX_B: &str = "0000000000000000000000000000000000000000000000000000000000000001";

#[test]
fn checksum_sums_file_picks_asset_line() {
    let text = format!(
        "{HEX_B}  yt-dlp\n{HEX_A}  yt-dlp_macos\n{HEX_B}  yt-dlp_macos.zip\n{HEX_B} *yt-dlp.exe\n"
    );
    assert_eq!(
        parse_checksum(&text, "yt-dlp_macos").as_deref(),
        Some(HEX_A)
    );
    assert_eq!(parse_checksum(&text, "yt-dlp.exe").as_deref(), Some(HEX_B));
    assert_eq!(parse_checksum(&text, "yt-dlp_linux"), None);
}

#[test]
fn checksum_binary_marker_crlf_and_uppercase() {
    let upper = HEX_A.to_ascii_uppercase();
    let text = format!("{upper} *deno-aarch64-apple-darwin.zip\r\n");
    assert_eq!(
        parse_checksum(&text, "deno-aarch64-apple-darwin.zip").as_deref(),
        Some(HEX_A)
    );
}

#[test]
fn checksum_single_line_sidecars() {
    let deno = format!("{HEX_A}  deno-x86_64-apple-darwin.zip\n");
    assert_eq!(
        parse_checksum(&deno, "deno-x86_64-apple-darwin.zip").as_deref(),
        Some(HEX_A)
    );
    assert_eq!(parse_checksum(&deno, "ffmpeg.zip"), None);
    let hex_only = format!("  {HEX_A}\n\n");
    assert_eq!(
        parse_checksum(&hex_only, "ffmpeg.zip").as_deref(),
        Some(HEX_A)
    );
}

#[test]
fn checksum_rejects_bad_hex_and_empty() {
    let short = &HEX_A[..63];
    let non_hex = format!("{}g", &HEX_A[..63]);
    for text in [
        String::new(),
        "\n \n".to_owned(),
        format!("{short}  ffmpeg.zip"),
        format!("{non_hex}  ffmpeg.zip"),
        format!("{HEX_A}0  ffmpeg.zip"),
        non_hex,
        format!("{HEX_A}  ffmpeg.zip.sig"),
        format!("ffmpeg.zip  {HEX_A}"),
    ] {
        assert_eq!(parse_checksum(&text, "ffmpeg.zip"), None, "{text:?}");
    }
}
