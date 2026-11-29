//! F6 T6.1 진행 줄 파싱 / T6.2 이상한 줄 무시.

use ytd_core::dto::Stage;
use ytd_core::progress::{ProgressEvent, parse_line};

fn download(percent: Option<f64>, speed: Option<&str>, eta: Option<u32>) -> Option<ProgressEvent> {
    Some(ProgressEvent::Download {
        percent,
        speed: speed.map(str::to_string),
        eta,
    })
}

#[test]
fn t6_1_spec_example_line() {
    assert_eq!(
        parse_line("[download]  42.0% of 50.00MiB at 3.10MiB/s ETA 00:37"),
        download(Some(42.0), Some("3.10MiB/s"), Some(37))
    );
}

#[test]
fn t6_1_speed_units_kept_raw() {
    for speed in ["512.00KiB/s", "3.10MiB/s", "1.25GiB/s", "900B/s"] {
        let line = format!("[download]   5.5% of ~1.00GiB at {speed} ETA 01:02:03 (frag 3/10)");
        assert_eq!(
            parse_line(&line),
            download(Some(5.5), Some(speed), Some(3723))
        );
    }
}

#[test]
fn t6_1_eta_forms_and_unknown() {
    assert_eq!(
        parse_line("[download]  10.0% of 5.00MiB at 1.00MiB/s ETA 59:59"),
        download(Some(10.0), Some("1.00MiB/s"), Some(3599))
    );
    assert_eq!(
        parse_line("[download]  10.0% of 5.00MiB at Unknown B/s ETA Unknown"),
        download(Some(10.0), None, None)
    );
    assert_eq!(
        parse_line("[download]  10.0% of 5.00MiB at 1.00MiB/s ETA --:--"),
        download(Some(10.0), Some("1.00MiB/s"), None)
    );
}

#[test]
fn t6_1_finished_and_template_lines() {
    assert_eq!(
        parse_line("[download] 100% of 50.00MiB in 00:00:12 at 4.00MiB/s"),
        download(Some(100.0), Some("4.00MiB/s"), None)
    );
    // --progress-template 의 _percent_str 앞 공백·N/A 합계
    assert_eq!(
        parse_line("[download]   0.3% of N/A at  12.00KiB/s ETA 00:05"),
        download(Some(0.3), Some("12.00KiB/s"), Some(5))
    );
}

fn item(
    n_of_m: (Option<u32>, Option<u32>),
    playlist: Option<&str>,
    title: Option<&str>,
) -> Option<ProgressEvent> {
    Some(ProgressEvent::Item {
        index: n_of_m.0,
        count: n_of_m.1,
        playlist_title: playlist.map(String::from),
        title: title.map(String::from),
    })
}

#[test]
fn t6_1_playlist_n_of_m() {
    assert_eq!(
        parse_line("[ytd-item] 2/5 My List\tMy Video Title"),
        item((Some(2), Some(5)), Some("My List"), Some("My Video Title"))
    );
    // 단일 영상: 재생목록 제목 빈칸. 영상 제목 속 탭은 첫 탭 뒤라 제목에 남는다.
    assert_eq!(
        parse_line("[ytd-item] NA/NA \tSingle\tPart"),
        item((None, None), None, Some("Single\tPart"))
    );
    // 탭 없는 마커는 전부 영상 제목.
    assert_eq!(
        parse_line("[ytd-item] NA/NA Single"),
        item((None, None), None, Some("Single"))
    );
    assert_eq!(
        parse_line("[download] Downloading item 3 of 12"),
        item((Some(3), Some(12)), None, None)
    );
}

#[test]
fn t6_1_file_marker_and_stage() {
    assert_eq!(
        parse_line("[ytd-file] /Users/a/Downloads/x.mp4"),
        Some(ProgressEvent::File {
            path: "/Users/a/Downloads/x.mp4".into()
        })
    );
    for line in [
        "[ytd-post] started Merger",
        "[ytd-post] finished ExtractAudio",
        "[Merger] Merging formats into \"x.mp4\"",
        "[ExtractAudio] Destination: x.mp3",
        "[EmbedThumbnail] ffmpeg: Adding thumbnail",
        "[Metadata] Adding metadata to \"x.mp4\"",
    ] {
        assert_eq!(
            parse_line(line),
            Some(ProgressEvent::Stage(Stage::Converting)),
            "{line}"
        );
    }
}

#[test]
fn t6_2_unparsable_lines_ignored() {
    for line in [
        "",
        "   ",
        "[youtube] abc: Downloading webpage",
        "[download] Destination: /tmp/x.mp4",
        "[download] x.mp4 has already been downloaded",
        "[download]",
        "[download] abc% of 5MiB",
        "[download] NaN% of 5MiB",
        "[download] 142.0% of 5MiB",
        "[download] -1% of 5MiB",
        "[download] Downloading item x of 5",
        "[ytd-item]",
        "[ytd-file]   ",
        // 다운로드 전 메타데이터 처리기는 변환 단계가 아니다.
        "[ytd-post] started MetadataParser",
        "[ytd-post] finished MetadataParser",
        "ERROR: [youtube] abc: Video unavailable",
        "random garbage \u{0}\u{1b}[31m",
        "download 42.0% of 50.00MiB",
    ] {
        assert_eq!(parse_line(line), None, "{line:?}");
    }
}

#[test]
fn t6_2_bad_fields_dropped_not_panicking() {
    assert_eq!(
        parse_line("[download]  42.0% of 50MiB at fast/s ETA 99999999999:00"),
        download(Some(42.0), None, None)
    );
    assert_eq!(
        parse_line("[download]  42.0% ETA 1:2:3:4"),
        download(Some(42.0), None, None)
    );
}
