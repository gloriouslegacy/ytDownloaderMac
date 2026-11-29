# ytDownloader for Mac

Windows 전용 [ytDownloader](https://github.com/gloriouslegacy/ytDownloader)(C#/.NET WPF)의 다운로드 기능을 macOS 로 옮긴 앱입니다. Tauri 2(Rust) + TypeScript 로 만들었고, macOS 12 이상의 Apple Silicon·Intel Mac 에서 하나의 universal 앱으로 동작합니다.

> English summary: A macOS port of the Windows ytDownloader. Paste URLs, get mp4 video or mp3 audio. yt-dlp, ffmpeg and Deno are downloaded automatically on first launch. Universal build for macOS 12+, unsigned — see "첫 실행" below (macOS 15+: System Settings > Privacy & Security > "Open Anyway"; macOS 14 or earlier: right-click > Open).

## 기능

- 여러 줄 입력창에 영상·재생목록·채널 URL 을 한 줄에 하나씩 넣어 큐에 추가(붙여넣기 버튼·드래그앤드롭)
- 큐를 하나씩 순차 다운로드, 항목별 진행률·속도·남은 시간, 현재 항목 건너뛰기·전체 중지·실패 항목 재시도
- 포맷: 영상 mp4(최고화질·1080p·720p·480p), 음원 mp3(VBR V0·커버·메타데이터)·오디오 원본·FLAC
- 자막(영상 포맷에서 별도 파일, 직접 자막이 없으면 자동 생성 자막)·썸네일·구조화 폴더, 재생목록·채널은 최근 N개
- 다운로드 기록(최근 500개), Finder 에서 보기, 큐에 다시 넣기
- macOS 알림 센터 알림, 한국어·영어, 라이트·다크 테마(시스템 추종)
- 앱 새 버전 확인(GitHub Releases), 다운로드 중 종료 확인

**예약 다운로드는 지원하지 않습니다**(원본 Windows 앱과의 차이).

### 외부 도구

앱 안에 도구를 넣지 않고, 첫 실행 때 CPU 에 맞는 파일을 앱 데이터 폴더로 내려받습니다(체크섬 확인). 인터넷 연결이 필요합니다.

| 도구 | 용도 | 받는 곳 |
|---|---|---|
| yt-dlp | 다운로드 | GitHub `yt-dlp/yt-dlp` Releases |
| ffmpeg / ffprobe | 병합·변환 | [ffmpeg.martin-riedl.de](https://ffmpeg.martin-riedl.de) |
| Deno | yt-dlp 의 YouTube 처리용 JS 런타임 | GitHub `denoland/deno` Releases |

yt-dlp 는 하루 한 번 새 버전을 확인하고, 설정 창에서 직접 업데이트할 수도 있습니다.

## 설치

1. [Releases](https://github.com/gloriouslegacy/ytDownloaderMac/releases) 에서 `ytDownloader_<버전>_universal.dmg` 를 받습니다.
2. dmg 를 열고 `ytDownloader.app` 을 응용 프로그램(Applications) 폴더로 끌어 놓습니다.

## 첫 실행

이 앱은 Apple 개발자 서명·공증을 받지 않았습니다. 처음 열면 macOS 가 "확인할 수 없음" 경고로 실행을 막을 수 있습니다.

- **macOS 15 (Sequoia) 이상**
  1. 앱을 한 번 열어 경고가 뜨면 닫습니다.
  2. **시스템 설정 > 개인정보 보호 및 보안** 을 열고 아래쪽 보안 항목의 **'그래도 열기'** 를 누릅니다(암호를 물으면 입력).
  3. 앱을 다시 열고 확인창에서 **열기** 를 누릅니다.
- **macOS 14 (Sonoma) 이하**
  1. Finder 에서 앱을 **우클릭(Control+클릭) → 열기** 를 고릅니다.
  2. 확인창에서 **열기** 를 누릅니다.

한 번 허용하면 다음부터는 그냥 열립니다. 이어서 도구 준비(내려받기)가 진행되고 "준비 완료" 가 뜨면 다운로드할 수 있습니다.

## 개발

필요한 것: Node.js 22, Rust(stable), Linux 에서 데스크톱 컴파일 확인 시 webkit2gtk-4.1 개발 패키지.

```sh
npm ci                       # 의존성 설치
npm run tauri dev            # 개발 실행
npm test                     # TS 단위 테스트(vitest)
npm run typecheck            # tsc
npm run check:imports        # TS import 규칙 검사
cargo test -p ytd-core -p ytd-engine -p ytd-platform   # Rust 테스트
cargo check -p ytd-desktop   # 데스크톱 컴파일 확인
cargo fmt --all --check
cargo clippy --workspace --exclude ytd-desktop -- -D warnings
```

macOS 릴리스 빌드(universal)는 GitHub Actions(`.github/workflows/release.yml`)에서 `v*` 태그 푸시 또는 수동 실행으로 만듭니다. 태그는 `src-tauri/tauri.conf.json` 의 `version` 과 같아야 합니다(예: `version` 1.0.0 → 태그 `v1.0.0`). 로컬 macOS 에서는 다음과 같습니다.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin
```

설계 문서는 `docs/` 아래에 있습니다(요구사항·기능명세·설계).

## 라이선스

MIT 라이선스입니다. 전문은 [LICENSE](LICENSE)를 보세요.
