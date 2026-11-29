//! F5 인자 생성(T5.1~T5.6).

use std::path::PathBuf;

use ytd_core::args::{ToolPaths, build, mask_for_log};
use ytd_core::format::{Format, FormatKind};
use ytd_core::options::{ItemOptions, SubtitleFormat, SubtitleOptions};

const URL: &str = "https://youtu.be/abc";

fn options() -> ItemOptions {
    ItemOptions {
        save_dir: PathBuf::from("/Users/a/Downloads"),
        subtitles: SubtitleOptions {
            enabled: false,
            lang: "ko".into(),
            format: SubtitleFormat::Srt,
        },
        thumbnail: false,
        structured: false,
        max_n: 50,
        single_only: false,
    }
}

fn paths() -> ToolPaths {
    ToolPaths {
        bin_dir: PathBuf::from("/data/bin"),
        deno: PathBuf::from("/data/bin/deno"),
        temp_dir: PathBuf::from("/data/tmp/7"),
    }
}

fn args(format: Format, options: &ItemOptions) -> Vec<String> {
    build(URL, format, options, &paths())
}

/// `flag` 바로 뒤 값들(여러 번 나오면 모두).
fn values<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
    args.windows(2)
        .filter(|w| w[0] == flag)
        .map(|w| w[1].as_str())
        .collect()
}

fn has(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn output(args: &[String]) -> &str {
    values(args, "-o")[0]
}

#[test]
fn t5_1_format_table() {
    let h = |n: u32| {
        format!(
            "bv*[height<={n}][vcodec^=avc1]+ba[acodec^=mp4a]/bv*[height<={n}]+ba/b[height<={n}]"
        )
    };
    let video = [
        (Format::Best, "bv*+ba/b".to_string()),
        (Format::P1080, h(1080)),
        (Format::P720, h(720)),
        (Format::P480, h(480)),
    ];
    for (format, selector) in video {
        let a = args(format, &options());
        assert_eq!(values(&a, "-f"), [selector.as_str()], "{format:?}");
        assert_eq!(values(&a, "--merge-output-format"), ["mp4"], "{format:?}");
        assert!(!has(&a, "-x"), "{format:?}");
    }
    let audio: [(Format, Option<&str>); 3] = [
        (Format::Mp3, Some("mp3")),
        (Format::AudioOriginal, None),
        (Format::Flac, Some("flac")),
    ];
    for (format, codec) in audio {
        let a = args(format, &options());
        assert_eq!(values(&a, "-f"), ["ba/b"], "{format:?}");
        assert!(has(&a, "-x"), "{format:?}");
        assert!(!has(&a, "--merge-output-format"), "{format:?}");
        let expected: Vec<&str> = codec.into_iter().collect();
        assert_eq!(values(&a, "--audio-format"), expected, "{format:?}");
        let mp3 = format == Format::Mp3;
        assert_eq!(values(&a, "--audio-quality") == ["0"], mp3, "{format:?}");
        assert_eq!(has(&a, "--embed-thumbnail"), mp3, "{format:?}");
        assert_eq!(has(&a, "--embed-metadata"), mp3, "{format:?}");
    }
    // URL 은 마지막, 바로 앞에 `--`.
    for format in Format::ALL {
        let a = args(format, &options());
        assert_eq!(a[a.len() - 2..], ["--", URL]);
        assert_eq!(a.iter().filter(|x| *x == "--").count(), 1);
    }
}

#[test]
fn t5_2_filename_template() {
    let tags = [
        (Format::Best, "best"),
        (Format::P1080, "1080p"),
        (Format::P720, "720p"),
        (Format::P480, "480p"),
        (Format::Mp3, "mp3"),
        (Format::AudioOriginal, "audio"),
        (Format::Flac, "flac"),
    ];
    for (format, tag) in tags {
        let a = args(format, &options());
        let bytes = 255 - 40 - " []".len() - tag.len();
        assert_eq!(output(&a), format!("%(ytd_name).{bytes}B [{tag}].%(ext)s"));
    }
    let a = args(Format::P1080, &options());
    assert_eq!(output(&a), "%(ytd_name).207B [1080p].%(ext)s");
    // 제목 복사본에만 대체 규칙을 건다(title 은 표시·메타데이터용으로 그대로).
    assert_eq!(values(&a, "--parse-metadata"), ["title:ytd_name"]);
    let rules: Vec<(&str, &str, &str)> = a
        .windows(4)
        .filter(|w| w[0] == "--replace-in-metadata")
        .map(|w| (w[1].as_str(), w[2].as_str(), w[3].as_str()))
        .collect();
    assert_eq!(rules[0], ("ytd_name", r"[/:\x00-\x1f\x7f]", "_"));
    assert!(rules.contains(&("ytd_name", r"\?", "？")));
    assert!(rules.contains(&("ytd_name", r"\\", "⧹")));
    assert_eq!(rules.len(), 8);
    assert!(rules.iter().all(|r| r.0 == "ytd_name"));
}

#[test]
fn t5_3_subtitles_video_only_with_auto() {
    let mut o = options();
    o.subtitles.enabled = true;
    for format in Format::ALL {
        let a = args(format, &o);
        let video = format.kind() == FormatKind::Video;
        assert_eq!(has(&a, "--write-subs"), video, "{format:?}");
        assert_eq!(has(&a, "--write-auto-subs"), video, "{format:?}");
        if video {
            assert_eq!(values(&a, "--sub-langs"), ["ko"]);
            assert_eq!(values(&a, "--convert-subs"), ["srt"]);
        } else {
            assert!(!has(&a, "--sub-langs"), "{format:?}");
        }
    }
    o.subtitles.format = SubtitleFormat::Vtt;
    o.subtitles.lang = "en-US".into();
    let a = args(Format::P720, &o);
    assert_eq!(values(&a, "--sub-langs"), ["en-US"]);
    assert_eq!(values(&a, "--convert-subs"), ["vtt"]);
    // 꺼져 있으면 영상도 자막 인자 없음.
    let a = args(Format::P720, &options());
    assert!(!has(&a, "--write-subs") && !has(&a, "--write-auto-subs"));
}

#[test]
fn t5_3_thumbnail_file_for_all_formats() {
    let mut o = options();
    o.thumbnail = true;
    for format in Format::ALL {
        assert!(has(&args(format, &o), "--write-thumbnail"), "{format:?}");
        assert!(
            !has(&args(format, &options()), "--write-thumbnail"),
            "{format:?}"
        );
    }
}

#[test]
fn t5_4_structured_folder() {
    let mut o = options();
    o.structured = true;
    let a = args(Format::P1080, &o);
    assert_eq!(
        output(&a),
        "%(ytd_uploader).255B/%(ytd_playlist|).255B/%(ytd_name).207B [1080p].%(ext)s"
    );
    assert_eq!(values(&a, "-P"), ["/Users/a/Downloads", "temp:/data/tmp/7"]);
    let a = args(Format::P1080, &options());
    assert!(!output(&a).contains('/'));
}

#[test]
fn t5_4_structured_folder_names_sanitized() {
    let mut o = options();
    o.structured = true;
    let a = args(Format::Mp3, &o);
    // 재생목록이 아니면 원본이 빈칸이라 필드가 안 생기고 `|` 기본값(빈칸)이 쓰인다.
    assert_eq!(
        values(&a, "--parse-metadata"),
        [
            "title:ytd_name",
            "uploader:ytd_uploader",
            "%(playlist_title|)s:ytd_playlist"
        ]
    );
    let rules = |field: &str| -> Vec<(String, String)> {
        a.windows(4)
            .filter(|w| w[0] == "--replace-in-metadata" && w[1] == field)
            .map(|w| (w[2].clone(), w[3].clone()))
            .collect()
    };
    // 폴더 이름도 파일명과 같은 대체 규칙(`/`·`:`→`_`, 나머지 전각)을 바이트 자르기 전에 받는다.
    for field in ["ytd_uploader", "ytd_playlist"] {
        assert_eq!(rules(field), rules("ytd_name"), "{field}");
    }
    assert_eq!(rules("ytd_name").len(), 8);
}

#[test]
fn t5_5_max_n_and_single_only() {
    let mut o = options();
    o.max_n = 7;
    let a = args(Format::Best, &o);
    assert_eq!(values(&a, "--playlist-items"), ["1:7"]);
    assert!(!has(&a, "--no-playlist"));
    o.single_only = true;
    let a = args(Format::Best, &o);
    assert!(has(&a, "--no-playlist"));
    // 재생목록 계속 진행은 yt-dlp 기본 ignoreerrors=only_download 몫이다. -i 는 자막·후처리 실패를
    // 성공으로 바꿔 F5 와 어긋나므로 넣지 않는다(process-control.md s3_marker).
    for single_only in [false, true] {
        o.single_only = single_only;
        let a = args(Format::Best, &o);
        assert!(!has(&a, "--ignore-errors") && !has(&a, "-i"));
    }
    // 이미 있는 파일은 다시 받지 않는다.
    assert!(has(&a, "--no-overwrites"));
}

#[test]
fn t5_6_tool_locations_and_output_protocol() {
    let a = args(Format::Mp3, &options());
    assert_eq!(values(&a, "--ffmpeg-location"), ["/data/bin"]);
    assert_eq!(values(&a, "--js-runtimes"), ["deno:/data/bin/deno"]);
    assert!(has(&a, "--ignore-config") && has(&a, "--newline") && has(&a, "--progress"));
    assert_eq!(values(&a, "--color"), ["never"]);
    assert_eq!(
        values(&a, "--progress-template"),
        [
            "download:[download] %(progress._percent_str)s of %(progress._total_bytes_str)s \
          at %(progress._speed_str)s ETA %(progress._eta_str)s",
            "postprocess:[ytd-post] %(progress.status)s %(progress.postprocessor)s",
        ]
    );
    assert_eq!(
        values(&a, "--print"),
        [
            "before_dl:[ytd-item] %(playlist_index)s/%(n_entries)s %(playlist_title|)s\t%(title)s",
            "after_move:[ytd-file] %(filepath)s",
        ]
    );
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn mask_for_log_hides_secret_option_values() {
    let secrets = [
        ("--cookies", "/c.txt"),
        ("--cookies-from-browser", "chrome"),
        ("--proxy", "socks5://p"),
        ("--password", "pw"),
        ("--username", "me"),
        ("--video-password", "vp"),
        ("--ap-password", "ap"),
        ("--add-header", "Authorization:Bearer x"),
    ];
    for (opt, value) in secrets {
        let a = strs(&[opt, value, "-f", "ba/b"]);
        assert_eq!(mask_for_log(&a), strs(&[opt, "***", "-f", "ba/b"]), "{opt}");
    }
    let a = strs(&["--proxy=http://u:p@h", "--cookies=/c.txt"]);
    assert_eq!(mask_for_log(&a), strs(&["--proxy=***", "--cookies=***"]));
}

#[test]
fn mask_for_log_hides_url_userinfo_and_token_query() {
    let url = "https://user:pass@example.com/v?v=abc&access_token=t1&API_KEY=k#frag";
    let masked = "https://***@example.com/v?v=abc&access_token=***&API_KEY=***#frag";
    assert_eq!(mask_for_log(&strs(&["--", url])), strs(&["--", masked]));
}

#[test]
fn mask_for_log_keeps_build_output_without_secrets() {
    let a = args(Format::Best, &options());
    assert_eq!(mask_for_log(&a), a);
}
