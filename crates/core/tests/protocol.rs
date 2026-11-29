//! F6 출력 프로토콜: args::build 가 넣는 템플릿을 채운 줄을 progress::parse_line 이 읽는다.

use std::path::PathBuf;

use ytd_core::args::{ToolPaths, build};
use ytd_core::dto::Stage;
use ytd_core::format::Format;
use ytd_core::options::{ItemOptions, SubtitleFormat, SubtitleOptions};
use ytd_core::progress::{ProgressEvent, parse_line};

/// `%(필드)s` 자리에 넣을 샘플 값. 모르는 필드면 템플릿이 바뀐 것이니 실패시킨다.
fn sample(field: &str) -> &'static str {
    match field {
        "playlist_index" => "2",
        "n_entries" => "5",
        "playlist_title|" => "My List",
        "title" => "My Title",
        "filepath" => "/Users/a/Downloads/x.mp4",
        "progress._percent_str" => " 42.0%",
        "progress._total_bytes_str" => "50.00MiB",
        "progress._speed_str" => "3.10MiB/s",
        "progress._eta_str" => "00:37",
        "progress.status" => "started",
        "progress.postprocessor" => "Merger",
        other => panic!("샘플 없는 필드: {other}"),
    }
}

/// `when:` / `types:` 접두어를 떼고 `%(…)s` 를 샘플로 채운 한 줄.
fn render(value: &str) -> String {
    let (_, mut rest) = value.split_once(':').expect("접두어");
    let mut line = String::new();
    while let Some(start) = rest.find("%(") {
        let end = rest[start..].find(")s").expect("닫는 )s") + start;
        line.push_str(&rest[..start]);
        line.push_str(sample(&rest[start + 2..end]));
        rest = &rest[end + 2..];
    }
    line + rest
}

#[test]
fn templates_round_trip_through_parse_line() {
    let options = ItemOptions {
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
    };
    let paths = ToolPaths {
        bin_dir: PathBuf::from("/data/bin"),
        deno: PathBuf::from("/data/bin/deno"),
        temp_dir: PathBuf::from("/data/tmp/7"),
    };
    let args = build("https://youtu.be/abc", Format::Best, &options, &paths);
    let events: Vec<Option<ProgressEvent>> = args
        .windows(2)
        .filter(|w| w[0] == "--print" || w[0] == "--progress-template")
        .map(|w| parse_line(&render(&w[1])))
        .collect();
    let expected = [
        ProgressEvent::Download {
            percent: Some(42.0),
            speed: Some("3.10MiB/s".into()),
            eta: Some(37),
        },
        ProgressEvent::Stage(Stage::Converting),
        ProgressEvent::Item {
            index: Some(2),
            count: Some(5),
            playlist_title: Some("My List".into()),
            title: Some("My Title".into()),
        },
        ProgressEvent::File {
            path: "/Users/a/Downloads/x.mp4".into(),
        },
    ];
    assert_eq!(events, expected.map(Some));
}
