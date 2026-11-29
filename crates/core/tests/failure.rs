//! F4 T4.5 실패 사유 매핑 ①~⑤·우선순위.

use ytd_core::dto::FailureReason;
use ytd_core::failure::map;

fn one(line: &str) -> FailureReason {
    map(&[line])
}

#[test]
fn t4_5_spec_example_private_video_wins() {
    let line = "ERROR: [youtube] abc: Private video. Sign in if you've been granted access";
    assert_eq!(
        one(line),
        FailureReason::Unavailable {
            raw: "[youtube] abc: Private video. Sign in if you've been granted access".into()
        }
    );
}

#[test]
fn t4_5_each_row() {
    assert_eq!(
        one("ERROR: Video unavailable"),
        FailureReason::Unavailable {
            raw: "Video unavailable".into()
        }
    );
    assert_eq!(
        one("ERROR: [youtube] x: Sign in to confirm your age"),
        FailureReason::LoginRequired
    );
    assert_eq!(
        one("ERROR: [youtube] x: This video is age-restricted"),
        FailureReason::LoginRequired
    );
    assert_eq!(
        one("ERROR: unable to write data: [Errno 28] No space left on device"),
        FailureReason::NoSpace
    );
    assert_eq!(
        one("ERROR: Postprocessing: Conversion failed!"),
        FailureReason::Postprocess
    );
    assert_eq!(
        one("ERROR: ffmpeg exited with code 1"),
        FailureReason::Postprocess
    );
    assert_eq!(
        one("ERROR: [generic] Unsupported URL: https://x.test/"),
        FailureReason::Raw {
            text: "[generic] Unsupported URL: https://x.test/".into()
        }
    );
}

#[test]
fn t4_5_case_insensitive() {
    assert_eq!(
        one("ERROR: VIDEO UNAVAILABLE"),
        FailureReason::Unavailable {
            raw: "VIDEO UNAVAILABLE".into()
        }
    );
    assert_eq!(one("ERROR: no SPACE left"), FailureReason::NoSpace);
    assert_eq!(one("ERROR: FFmpeg not found"), FailureReason::Postprocess);
}

#[test]
fn t4_5_priority_top_row_first() {
    assert_eq!(
        one("ERROR: Video unavailable; ffmpeg; No space left; age-restricted"),
        FailureReason::Unavailable {
            raw: "Video unavailable; ffmpeg; No space left; age-restricted".into()
        }
    );
    assert_eq!(
        one("ERROR: Sign in to confirm; No space left; ffmpeg"),
        FailureReason::LoginRequired
    );
    assert_eq!(
        one("ERROR: ffmpeg: No space left on device"),
        FailureReason::NoSpace
    );
}

#[test]
fn t4_5_last_error_line_used() {
    let lines = [
        "[youtube] abc: Downloading webpage".to_string(),
        "ERROR: Video unavailable".to_string(),
        "WARNING: something".to_string(),
        "ERROR: No space left on device".to_string(),
        "[download] 10.0% of 5MiB".to_string(),
    ];
    assert_eq!(map(&lines), FailureReason::NoSpace);
}

#[test]
fn t4_5_postprocessing_line_counts() {
    let lines = [
        "ERROR: Video unavailable",
        "Postprocessing: Conversion failed!",
    ];
    assert_eq!(map(&lines), FailureReason::Postprocess);
}

#[test]
fn t4_5_no_error_line_falls_back_to_last_line() {
    assert_eq!(
        map(&["Killed"]),
        FailureReason::Raw {
            text: "Killed".into()
        }
    );
    let empty: [&str; 0] = [];
    assert_eq!(
        map(&empty),
        FailureReason::Raw {
            text: String::new()
        }
    );
}
