use ytd_core::format::Format;
use ytd_core::intake::{Intake, MAX_LINE_BYTES, MAX_LINES, parse};

const NONE: [(&str, Format); 0] = [];

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

// T3.1 여러 줄 파싱(공백·빈 줄·잘못된 줄)
#[test]
fn t3_1_spec_example_two_items() {
    let got = parse(
        "https://youtu.be/abc\n\nhttps://www.youtube.com/@chan",
        Format::Mp3,
        NONE,
    );
    assert_eq!(
        got,
        Intake {
            urls: strings(&["https://youtu.be/abc", "https://www.youtube.com/@chan"]),
            ..Intake::default()
        }
    );
}

#[test]
fn t3_1_trims_ignores_blank_and_keeps_invalid_raw() {
    let text = "  https://a.example/1 \r\n\t\n   \nhello\r\n ftp://x/y \nhttp://b.example/2";
    let got = parse(text, Format::Best, NONE);
    assert_eq!(
        got.urls,
        strings(&["https://a.example/1", "http://b.example/2"])
    );
    assert_eq!(got.invalid, strings(&["hello", " ftp://x/y "]));
    assert_eq!(got.duplicates, 0);
    assert!(got.unprocessed.is_empty());
}

#[test]
fn t3_1_scheme_rules() {
    let text =
        "HTTPS://A.example/x\nhttps://\nhttp:/a\nwww.youtube.com/watch?v=1\nhttpsx://a\nhttp";
    let got = parse(text, Format::Best, NONE);
    assert_eq!(got.urls, strings(&["HTTPS://A.example/x"]));
    assert_eq!(got.invalid.len(), 5);
}

#[test]
fn t3_1_control_whitespace_and_long_lines_invalid() {
    let long = format!("https://a/{}", "x".repeat(MAX_LINE_BYTES));
    let text = format!("https://a/\0b\nhttps://a/\u{7}\nhttps://a b\nhttps://a/\u{a0}x\n{long}");
    let got = parse(&text, Format::Best, NONE);
    assert!(got.urls.is_empty());
    assert_eq!(got.invalid.len(), 5);
}

#[test]
fn t3_1_lone_cr_separates_lines() {
    let got = parse("https://a/1\rhttps://a/2", Format::Best, NONE);
    assert_eq!(got.urls, strings(&["https://a/1", "https://a/2"]));
}

#[test]
fn t3_1_empty_input() {
    assert_eq!(parse("", Format::Best, NONE), Intake::default());
    assert_eq!(parse(" \n\r\n\t", Format::Best, NONE), Intake::default());
}

#[test]
fn t3_1_lines_over_limit_left_unprocessed() {
    let mut text: String = (0..MAX_LINES)
        .map(|i| format!("https://a/{i}\n\n"))
        .collect();
    text.push_str("https://a/over\n bad ");
    let got = parse(&text, Format::Best, NONE);
    assert_eq!(got.urls.len(), MAX_LINES);
    assert!(got.invalid.is_empty());
    assert_eq!(got.unprocessed, strings(&["https://a/over", " bad "]));
}

// T3.3 중복 판정
#[test]
fn t3_3_duplicate_within_input_added_once() {
    let text = "https://a/1\n  https://a/1\t\nhttps://a/2\nhttps://a/1";
    let got = parse(text, Format::Best, NONE);
    assert_eq!(got.urls, strings(&["https://a/1", "https://a/2"]));
    assert_eq!(got.duplicates, 2);
    assert!(got.invalid.is_empty());
}

#[test]
fn t3_3_existing_same_format_is_duplicate() {
    let existing = [("https://a/1", Format::Mp3), ("https://a/2", Format::Best)];
    let got = parse(
        "https://a/1\nhttps://a/2\nhttps://a/3",
        Format::Mp3,
        existing,
    );
    assert_eq!(got.urls, strings(&["https://a/2", "https://a/3"]));
    assert_eq!(got.duplicates, 1);
}

#[test]
fn t3_3_no_normalization() {
    let existing = [("https://a/1", Format::Best)];
    let text = "https://a/1/\nHTTPS://a/1\nhttps://a/1?\nhttps://a/1";
    let got = parse(text, Format::Best, existing);
    assert_eq!(
        got.urls,
        strings(&["https://a/1/", "HTTPS://a/1", "https://a/1?"])
    );
    assert_eq!(got.duplicates, 1);
}

#[test]
fn t3_3_invalid_repeats_are_not_duplicates() {
    let got = parse("hello\nhello", Format::Best, NONE);
    assert_eq!(got.invalid, strings(&["hello", "hello"]));
    assert_eq!(got.duplicates, 0);
}
