//! 항목 → yt-dlp 인자, F5 표·URL 앞 `--` (F5). 진행·마커 줄 형식은 docs/design/process-control.md.

use std::path::{Path, PathBuf};

use crate::format::{Format, FormatKind};
use crate::options::{ItemOptions, SubtitleFormat, SubtitleOptions};

/// 실행에 쓰는 경로. yt-dlp 실행 파일은 `ProcSpec::program` 이라 인자에 들어가지 않는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolPaths {
    /// 앱 데이터 `bin/` — ffmpeg·ffprobe 가 있는 폴더(`--ffmpeg-location`).
    pub bin_dir: PathBuf,
    /// deno 실행 파일(`--js-runtimes deno:<경로>`).
    pub deno: PathBuf,
    /// 항목 임시 폴더 `<앱데이터>/tmp/<item-id>`(`-P temp:`).
    pub temp_dir: PathBuf,
}

/// 출력 프로토콜(process-control.md). 태그는 `progress::parse_line` 이 같은 상수로 읽고,
/// 템플릿 안 태그와의 일치는 tests/protocol.rs 가 지킨다.
pub const ITEM_TAG: &str = "[ytd-item]";
pub const FILE_TAG: &str = "[ytd-file]";
pub const POST_TAG: &str = "[ytd-post]";
pub const PROGRESS_TEMPLATE: &str = "download:[download] %(progress._percent_str)s of \
     %(progress._total_bytes_str)s at %(progress._speed_str)s ETA %(progress._eta_str)s";
/// 후처리 진행. `--print` 가 quiet 를 켜 `[Merger]` 등 줄이 안 나올 수 있어 변환 단계는 이 줄로 잡는다.
pub const POST_TEMPLATE: &str =
    "postprocess:[ytd-post] %(progress.status)s %(progress.postprocessor)s";
/// `n/m 재생목록제목<TAB>영상제목`. 재생목록이 아니면 재생목록 제목이 빈칸(`|` 기본값).
/// 제목 안 공백과 구분하려 탭으로 나누고, 해석은 첫 탭 기준(progress::parse_line).
pub const ITEM_MARKER: &str =
    "before_dl:[ytd-item] %(playlist_index)s/%(n_entries)s %(playlist_title|)s\t%(title)s";
pub const FILE_MARKER: &str = "after_move:[ytd-file] %(filepath)s";

/// 파일명용 제목 필드. title 은 표시·메타데이터 삽입에 그대로 두고 이 복사본만 바꾼다.
const NAME_FIELD: &str = "ytd_name";
/// 구조화 폴더용 복사본(원본 → 필드). 재생목록이 아니면 원본이 비어 필드가 안 생긴다(`|` 기본값 빈칸).
const FOLDER_FIELDS: [(&str, &str); 2] = [
    ("uploader", "ytd_uploader"),
    ("%(playlist_title|)s", "ytd_playlist"),
];
/// `/`·`:`·제어문자 → `_`(F5). 나머지는 yt-dlp 가 바이트 자르기 뒤 전각으로 바꿔 길이가 늘기 때문에
/// 자르기 전에 같은 전각 문자로 미리 바꾼다(yt-dlp sanitize_filename 과 같은 대응).
const NAME_RULES: [(&str, &str); 8] = [
    (r"[/:\x00-\x1f\x7f]", "_"),
    ("\"", "\u{ff02}"),
    (r"\*", "\u{ff0a}"),
    ("<", "\u{ff1c}"),
    (">", "\u{ff1e}"),
    (r"\?", "\u{ff1f}"),
    (r"\|", "\u{ff5c}"),
    (r"\\", "\u{29f9}"),
];
/// 파일명 상한(F5)과, `]` 뒤에 붙는 꼬리(`.ko-KR.srt`·`.f137.mp4.part`·`.temp.mp4` 등) 몫.
const NAME_MAX_BYTES: usize = 255;
const SUFFIX_RESERVE_BYTES: usize = 40;

/// 항목 하나의 yt-dlp argv(실행 파일 제외). 셸을 거치지 않으므로 인용 없이 그대로 넘긴다.
pub fn build(url: &str, format: Format, options: &ItemOptions, paths: &ToolPaths) -> Vec<String> {
    let mut args: Vec<String> = [
        "--ignore-config",
        "--newline",
        "--color",
        "never",
        "--no-overwrites",
        "--progress",
        "--progress-template",
        PROGRESS_TEMPLATE,
        "--progress-template",
        POST_TEMPLATE,
        "--print",
        ITEM_MARKER,
        "--print",
        FILE_MARKER,
        "--ffmpeg-location",
    ]
    .map(String::from)
    .to_vec();
    args.push(path_str(&paths.bin_dir));
    args.extend([
        "--js-runtimes".into(),
        format!("deno:{}", path_str(&paths.deno)),
    ]);
    args.extend(["-P".into(), path_str(&options.save_dir)]);
    args.extend(["-P".into(), format!("temp:{}", path_str(&paths.temp_dir))]);
    args.extend(format_args(format));
    if options.subtitles.enabled && format.kind() == FormatKind::Video {
        args.extend(subtitle_args(&options.subtitles));
    }
    if options.thumbnail {
        args.push("--write-thumbnail".into());
    }
    args.extend(["--playlist-items".into(), format!("1:{}", options.max_n)]);
    if options.single_only {
        args.push("--no-playlist".into());
    }
    args.extend(name_args(options.structured));
    args.extend(["-o".into(), output_template(format, options.structured)]);
    args.extend(["--".into(), url.into()]);
    args
}

/// 파일명·구조화 폴더 이름용 복사본을 만들고 대체 규칙을 건다(F5).
fn name_args(structured: bool) -> Vec<String> {
    let folders: &[(&str, &str)] = if structured { &FOLDER_FIELDS } else { &[] };
    let mut args = Vec::new();
    for (source, field) in [("title", NAME_FIELD)].iter().chain(folders) {
        args.extend(["--parse-metadata".into(), format!("{source}:{field}")]);
        for (pattern, replacement) in NAME_RULES {
            args.extend(["--replace-in-metadata", field, pattern, replacement].map(String::from));
        }
    }
    args
}

/// F5 포맷 표: 형식 선택자와 후처리.
fn format_args(format: Format) -> Vec<String> {
    let video = |selector: String| {
        vec![
            "-f".into(),
            selector,
            "--merge-output-format".into(),
            "mp4".into(),
        ]
    };
    let height = |h: u16| {
        video(format!(
            "bv*[height<={h}][vcodec^=avc1]+ba[acodec^=mp4a]/bv*[height<={h}]+ba/b[height<={h}]"
        ))
    };
    let audio = |extra: &[&str]| {
        let mut args: Vec<String> = ["-f", "ba/b", "-x"].map(String::from).to_vec();
        args.extend(extra.iter().map(|s| s.to_string()));
        args
    };
    match format {
        Format::Best => video("bv*+ba/b".into()),
        Format::P1080 => height(1080),
        Format::P720 => height(720),
        Format::P480 => height(480),
        Format::Mp3 => audio(&[
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
            "--embed-thumbnail",
            "--embed-metadata",
        ]),
        Format::AudioOriginal => audio(&[]),
        Format::Flac => audio(&["--audio-format", "flac"]),
    }
}

/// 자막(영상 포맷만). 직접 자막을 먼저 채우고 같은 언어가 없을 때만 자동 자막을 쓰는 것이 yt-dlp 동작이다.
fn subtitle_args(subs: &SubtitleOptions) -> Vec<String> {
    let ext = match subs.format {
        SubtitleFormat::Srt => "srt",
        SubtitleFormat::Vtt => "vtt",
    };
    let mut args: Vec<String> = ["--write-subs", "--write-auto-subs", "--sub-langs"]
        .map(String::from)
        .to_vec();
    args.extend([subs.lang.clone(), "--convert-subs".into(), ext.into()]);
    args
}

/// `제목 [화질].확장자`, 구조화 폴더면 `업로더/재생목록/` 을 앞에 둔다.
fn output_template(format: Format, structured: bool) -> String {
    let tag = format.quality_tag();
    let title_bytes = NAME_MAX_BYTES - " []".len() - tag.len() - SUFFIX_RESERVE_BYTES;
    let name = format!("%({NAME_FIELD}).{title_bytes}B [{tag}].%(ext)s");
    if structured {
        // 재생목록이 아니면 `업로더//파일` 이 되어 POSIX 에서 `업로더/파일` 과 같다
        // (yt-dlp 는 템플릿 값 안의 `/` 를 바꿔 버려 조건부 `/` 를 만들 수 없다).
        let [(_, uploader), (_, playlist)] = FOLDER_FIELDS;
        format!("%({uploader}).{NAME_MAX_BYTES}B/%({playlist}|).{NAME_MAX_BYTES}B/{name}")
    } else {
        name
    }
}

/// 로그에 남기면 안 되는 값을 받는 옵션(D5, V4 대비). 다음 인자나 `=` 뒤 값을 가린다.
const SECRET_OPTIONS: [&str; 8] = [
    "--cookies",
    "--cookies-from-browser",
    "--proxy",
    "--password",
    "--username",
    "--video-password",
    "--ap-password",
    "--add-header",
];
/// URL 쿼리 이름(소문자)에 이 조각이 들어가면 값을 가린다.
const SECRET_QUERY_KEYS: [&str; 5] = ["token", "key", "pass", "secret", "auth"];
const MASK: &str = "***";

/// 로그용 인자 사본: 비밀 옵션 값·URL userinfo·쿼리의 토큰류 값을 `***` 로 바꾼다.
pub fn mask_for_log(args: &[String]) -> Vec<String> {
    let mut hide_next = false;
    args.iter()
        .map(|arg| {
            if std::mem::take(&mut hide_next) {
                return MASK.to_string();
            }
            if let Some((opt, _)) = arg.split_once('=')
                && SECRET_OPTIONS.contains(&opt)
            {
                return format!("{opt}={MASK}");
            }
            hide_next = SECRET_OPTIONS.contains(&arg.as_str());
            mask_url(arg)
        })
        .collect()
}

/// `scheme://user:pass@host/path?token=x#frag` → `scheme://***@host/path?token=***#frag`.
fn mask_url(arg: &str) -> String {
    let Some(scheme_end) = arg.find("://") else {
        return arg.to_string();
    };
    let (head, rest) = arg.split_at(scheme_end + 3);
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = match authority.rsplit_once('@') {
        Some((_, host)) => format!("{MASK}@{host}"),
        None => authority.to_string(),
    };
    let (before_frag, frag) = tail.split_at(tail.find('#').unwrap_or(tail.len()));
    let path = match before_frag.split_once('?') {
        Some((path, query)) => {
            let params: Vec<String> = query.split('&').map(mask_param).collect();
            format!("{path}?{}", params.join("&"))
        }
        None => before_frag.to_string(),
    };
    format!("{head}{host}{path}{frag}")
}

fn mask_param(param: &str) -> String {
    let Some((key, _)) = param.split_once('=') else {
        return param.to_string();
    };
    let lower = key.to_ascii_lowercase();
    if SECRET_QUERY_KEYS.iter().any(|s| lower.contains(s)) {
        format!("{key}={MASK}")
    } else {
        param.to_string()
    }
}

fn path_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
