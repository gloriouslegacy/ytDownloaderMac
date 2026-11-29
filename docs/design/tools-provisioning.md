# 0002 도구 받기·검증·교체 (F1·F2)
상태: 확정      날짜: 2026-11-30

## 조건
S1·S2, F1·F2, C1(macOS 12+ Universal)·C3(받아서 앱 데이터 폴더에)·C4(서명 없음), V3(OS 별 URL·경로).
한 줄: 도구 4개를 "최신 리다이렉트로 버전 얻기 → 받기 → SHA-256 검증 → 압축 해제 → quarantine 제거 → `--version` 성공 → 원자 교체" 한 흐름으로 다룬다.

## 결정

### 소스 표 (지금 도입, core `tools.rs`, `Platform{os, arch}` 키)
| 도구 | macOS arm64 | macOS x86_64 | 버전 얻는 법 | 체크섬 |
|---|---|---|---|---|
| yt-dlp | `github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos`(universal, 두 아키텍처 같은 파일) | 같음 | 302 `Location` 의 `/releases/download/<tag>/` | 같은 태그의 `SHA2-256SUMS` 에서 `yt-dlp_macos` 줄 |
| deno | `.../denoland/deno/releases/latest/download/deno-aarch64-apple-darwin.zip` | `deno-x86_64-apple-darwin.zip` | 302 `Location` 의 태그(`v2.9.8`) | 같은 경로 + `.sha256sum` (`<hex>  <파일명>`) |
| ffmpeg / ffprobe | `ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/release/{ffmpeg,ffprobe}.zip` | `.../macos/amd64/release/...` | 307 `Location` 의 `/download/macos/<arch>/<빌드ID>_<버전>/` 에서 `<버전>` | 최종 URL + `.sha256` (`<hex>  ffmpeg.zip`) |
- 해석은 `ToolSource` enum 두 변종(`GithubLatest`·`RiedlLatest`)이 "리다이렉트 Location 파싱 → (버전, 최종 URL, 체크섬 URL)" 을 같은 모양으로 돌려준다. 파싱은 core 순수 함수(Location 문자열 → 버전), 요청은 platform `Http::resolve_redirect`.
- GitHub API(`api.github.com`)는 쓰지 않는다 — 익명 한도 60회/시간을 피하고, `releases/latest` 는 프리릴리스·드래프트를 정의상 빼므로 F12 의 "프리릴리스 무시"도 같은 방식으로 얻는다.
- 개발용 Linux 행 [제안, 사용자 승인]: `yt-dlp_linux`/`yt-dlp_linux_aarch64`, riedl `linux/{amd64,arm64}`, deno `*-unknown-linux-gnu.zip`. 지원 대상이 아니라 Linux 개발 PC 에서 실제 다운로드 E2E 를 돌리기 위함. 표 행 추가뿐이라 V3 의 선지불.

### 설치·교체 흐름 (지금 도입, engine `tool_manager.rs`)
1. `bin/.staging/<tool>-<op순번>` 로 받는다(진행률 이벤트 `tools:state`). 30초 무수신이면 실패.
2. SHA-256 비교(platform `sha2` 스트리밍). 불일치 → 삭제, 사유 코드 `ChecksumMismatch`.
3. zip 이면 staging 안에 해제(platform `archive.rs`, 멤버 1개만 꺼냄 — 경로 탈출 방지로 파일명만 사용).
4. 권한 0755, macOS 면 `com.apple.quarantine` xattr 제거(platform `os_macos.rs`, 없으면 무시).
5. `<bin> --version`(ffmpeg/ffprobe 는 `-version`) 20초 안에 종료 코드 0 → 버전 문자열 확보. 실패 → 삭제, `VersionCheckFailed`.
6. `rename(staging, bin/<tool>)`(같은 볼륨이라 원자적), `tools.json` 갱신. ffmpeg·ffprobe 는 둘 다 5단계를 통과해야 둘 다 교체.
7. 어느 단계든 실패 → staging 삭제, 기존 `bin/<tool>` 유지(F2), 사유 코드 + 상세를 이벤트로.
- 시작 시 `bin/.staging/` 청소(F13 중단 잔여물).
- F2 큐 확인: 교체 직전에 queue_runner 에 `IsIdle` 질의 — 대기·진행 0 이 아니면 거부(`QueueBusy`), 자동 확인이면 시각 미갱신.
- 업데이트 판정: 리다이렉트 버전 ≠ `tools.json` 버전이면 받는다(대소 비교 안 함 — yt-dlp 는 날짜, ffmpeg 는 9.1, deno 는 semver 라 "다르면 최신으로"가 가장 단순). 롤백된 릴리스도 따라간다.
- 24시간 판정은 core 순수 함수 `due_for_check(last: Option<t>, now) -> bool`(`now - last >= 24h`), 시각은 `Clock` 포트.

### Apple Silicon 서명·quarantine (지금 도입)
- ad-hoc 재서명은 **하지 않는다**. [실측] 받은 바이너리 4종 모두 `LC_CODE_SIGNATURE` 가 있다. arm64 는 서명 없는 코드가 커널에서 거부되는데, 이미 서명돼 있으므로 내용을 바꾸지 않는 한 유효. 우리는 압축 해제만 한다.
- 도입 조건: 5단계가 SIGKILL(신호 9)로 끝나는 현상이 macOS 수동 점검에서 나오면 `/usr/bin/codesign -s - -f <bin>` 를 5단계 앞에 넣는다.
- quarantine: 앱이 reqwest 로 직접 쓴 파일엔 보통 붙지 않는다 [추정 — Info.plist `LSFileQuarantineEnabled` 를 켠 앱만 자동 부여]. 그래도 제거를 4단계에 둔다(비용 0, 붙어 있으면 Gatekeeper 가 CLI 실행을 막을 수 있음).

## 근거 (외부 사실 확인 2026-11-30)
- ① ffmpeg 배포처 [실측]: martin-riedl.de 는 macOS arm64·amd64 각각 release 9.1 의 `ffmpeg.zip`·`ffprobe.zip` + `.sha256` 제공, 리다이렉트 `redirect/latest/macos/arm64/release/ffmpeg.zip` → 307 `/download/macos/arm64/1795207104_9.1/ffmpeg.zip`. Mach-O 최소 OS: arm64 ffprobe `12.0`, amd64 ffprobe `12.0`(zip 안 멤버를 직접 파싱). `versions.txt` 설정에 `--enable-libmp3lame`·`--enable-gpl` 확인(F5 mp3 V0 가능). 주의: `.sha256` 는 **최종 URL** 에만 있고 리다이렉트 URL+`.sha256` 은 404.
- 대안 배포처: evermeet.cx — API `evermeet.cx/ffmpeg/info/ffmpeg/release` 가 버전(9.1)·zip URL·GPG `.sig` 를 준다 [실측], SHA-256 없음 [실측], Intel 전용 [추정]. eugeneware/ffmpeg-static GitHub 릴리스 — `ffmpeg-darwin-{arm64,x64}.gz`·`ffprobe-darwin-*` 있음, 버전 b6.1.1(2025-11-14, 오래됨) [실측], 체크섬 파일 없고 API `digest`(sha256) 만 [실측]. yt-dlp/FFmpeg-Builds 는 Windows·Linux 만, macOS 없음 [실측]. osxexperts.net — arm64 전용·API 없음 [추정]. Homebrew 병은 dylib 의존이라 단독 실행 불가 [추정].
- ② [실측] yt-dlp 최신 `2026.11.23` 자산 `yt-dlp_macos`(README: "Universal MacOS (10.15+)"), `yt-dlp_macos.zip`(unpackaged, 자체 업데이트 없음), `SHA2-256SUMS`·`.sig`. Mach-O: x86_64 최소 10.13, arm64 최소 11.0, 둘 다 서명 있음. 공식 실행 파일에 yt-dlp-ejs 포함("not needed if you are using an official executable"), JS 런타임은 `--js-runtimes deno:<경로>`. deno 최신 `v2.9.8` 자산 `deno-{aarch64,x86_64}-apple-darwin.zip` + `.zip.sha256sum`, Mach-O 최소 `12.0`(두 아키텍처) — **macOS 12 가 하한과 정확히 같다**. deno 가 하한을 13 으로 올리면 C1 이 깨진다(열린 문제).
- ③ [실측] 서명 존재는 위. quarantine 자동 부여 규칙은 [추정].
- GitHub `releases/latest/download/<asset>` → 302 `releases/download/<tag>/<asset>` [실측], `releases/latest` → 302 `releases/tag/<tag>` [실측]. `gloriouslegacy/ytDownloaderMac/releases/latest` 는 현재 **404**(릴리스 없음) [실측] → F12 는 404 를 "릴리스 없음 = 조용히 로그" 로 처리.

## 검토한 대안
| 안 | 얻는 것 | 포기하는 것 |
|---|---|---|
| **리다이렉트 + 게시된 체크섬 파일(채택)** | API 한도 없음, 도구 4개·앱 확인이 한 방식, 체크섬이 배포처 공식 | 리다이렉트 경로 모양에 의존(바뀌면 core 파서 1곳 수정) |
| GitHub API `releases/latest` + 자산 `digest` | 한 번의 JSON 으로 버전·URL·sha256 | 익명 60회/시간, `digest` 는 최근 업로드 자산에만 있음 [추정], riedl 은 어차피 따로 |
| ffmpeg = evermeet.cx | 오래된 배포처, 버전 JSON API | Intel 전용 [추정] → arm64 에서 Rosetta 필요, SHA-256 없음(GPG 검증은 키 관리 필요) |
| ffmpeg = ffmpeg-static(GitHub) | GitHub 호스팅 안정성, 두 아키텍처 | 6.1.1 로 오래됨, 갱신 중단 위험, 체크섬 파일 없음 |
| yt-dlp = `yt-dlp_macos.zip`(onedir) | 실행마다 임시 압축 해제 없음 → 시작 빠름, SIGKILL 시 `_MEI*` 잔여 없음 | 파일이 폴더째(수백 개) → 원자 교체가 폴더 rename, 명세 F1 가정과 다름 |
| 실패 시 자동 재시도 | 일시 장애 흡수 | 명세는 사용자 [재시도] — 동작이 달라짐 |

## 결과
- core `tools.rs`(소스 표·Location 파서·24h 판정), `version.rs`(semver, F12) / engine `tool_manager.rs` / platform `http.rs`·`archive.rs`·`os_macos.rs`.
- 사유 코드: `Network`·`Http{status}`·`ChecksumMismatch`·`Extract`·`VersionCheckFailed`·`NotWritable`·`QueueBusy` → TS 가 F1 문구로 번역.
- 로그: `op=tools-install-<n> tool=ffmpeg bytes=… dur_ms=… result=ok|<code>`.
- 사용자 승인: ffmpeg 배포처(권장 martin-riedl.de), Linux 개발용 소스 행.

## 승인 (2026-11-30 사용자)
- ffmpeg/ffprobe 배포처: martin-riedl.de 확정.
- 개발용 Linux 소스 행 추가 확정.

## 구현 확정 (2026-11-30 · s2_http_r2)
- core HttpError: Network(연결·DNS) / Timeout / Status(4xx·5xx) / Io(로컬 쓰기) / Invalid(Location 없음·본문 상한·UTF-8). engine 사유 코드 매핑: Network·Timeout·Invalid → Network("네트워크 연결 실패" 계열), Status → Http{status}, Io → NotWritable. 체크섬 불일치는 engine 이 Checksum 코드로.
- 부분 파일 삭제 실패는 원래 오류 유지 + WARN 로그.
- ByteProgress 는 수명 매개변수(`ByteProgress<'a>`)라 engine 이 지역 변수를 빌리는 클로저를 넘길 수 있다.
