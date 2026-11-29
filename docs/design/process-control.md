# 0003 yt-dlp 실행·출력 해석·종료 (F4·F5·F6·F13)
상태: 확정      날짜: 2026-11-30

## 조건
S4·S5·S6·S11, F4·F5·F6·F13, Q1(UI 무정지)·Q2(자식 프로세스 미잔존), V3(프로세스 제어를 OS 별로), V4(인자 추가).
한 줄: 항목 1개 = yt-dlp 프로세스 그룹 1개 + 임시 폴더 1개. 취소는 그룹 전체에 신호, 정리는 폴더째 삭제.

## 결정

### 포트 (지금 도입, core `ports.rs`)
```
ProcessRunner::spawn(spec: ProcSpec{program, args: Vec<OsString>, env, cwd}, on_line: LineSink) -> Result<Box<dyn ProcHandle>, SpawnError>
ProcHandle::wait() -> ExitInfo{code: Option<i32>, signal: Option<i32>}      (async)
ProcHandle::terminate(grace: Duration) -> TerminateReport{forced: bool, ms}  (async)
LineSink = Box<dyn Fn(Stream /*Out|Err*/, String) + Send + Sync>
```
- 실제 구현(platform `process_unix.rs`, macOS·Linux 공통): `tokio::process::Command` + `process_group(0)` 로 **새 프로세스 그룹의 리더**로 띄운다. `terminate` = `killpg(pgid, SIGTERM)` → 최대 3초 동안 `kill(-pgid, 0)` 이 ESRCH 가 될 때까지 대기 → 남으면 `killpg(pgid, SIGKILL)`. stdout·stderr 는 tokio 태스크 2개가 줄 단위로 읽어 `on_line` 호출(메인 스레드 아님 → Q1).
- 셸을 거치지 않는다(argv 배열). URL 은 항상 `--` 뒤에 둔다(F3 이 http/https 만 받지만 `-` 로 시작하는 옵션 주입을 이중으로 막음).
- 가짜(engine 테스트): 줄 목록·종료 코드·지연을 스크립트로 받는 `FakeRunner`. T4.1~T4.4, T13.2 를 Linux 에서 돌린다.
- Linux 실제 구현 테스트(platform `tests/process.rs`): `sh -c 'sleep 60 & sleep 60 & wait'` 를 띄우고 terminate 뒤 그룹이 비었는지 확인 — macOS 와 같은 POSIX 동작이라 Q2 의 핵심을 Linux 에서 검증.
- V3 Windows: `process_windows.rs` 에서 Job Object(`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) — 도입 조건: V3 확정.

### 항목 실행 (지금 도입, engine `download_job.rs`)
1. `tmp/<item-id>/` 생성. 인자는 core `args::build(&item, &paths) -> Vec<String>`(순수, F5 표 그대로).
2. 공통 인자: `--ignore-config`(사용자 `~/.config/yt-dlp` 무시), `--newline`, `--color never`, `--ffmpeg-location <bin>`, `--js-runtimes deno:<bin>/deno`, `-P <저장 폴더>`, `-P temp:<앱데이터>/tmp/<item-id>`, `-o <템플릿>`, `--` `<url>`. 환경변수 `PATH=<bin>:/usr/bin:/bin`.
3. 줄 → core `progress::parse_line(&str) -> Option<ProgressEvent>`(F6), `ERROR:`/후처리 줄 보관 → 종료 시 core `failure::map(lines) -> FailureReason`(F4 ①~⑤).
4. 종료 코드 0 → 완료(이미 있음 판정은 출력의 `has already been downloaded` 줄 [추정, 구현 때 실측]). 그 밖 → 실패. 끝나면 `tmp/<item-id>/` 삭제.
5. 건너뛰기·전체 중지·앱 종료: `terminate(3초)` → 폴더 삭제 → 상태 Skipped. 중간 파일(.part·조각·병합 전 스트림)은 `-P temp:` 때문에 저장 폴더에 생기지 않으므로 F4 "임시 파일 삭제"가 폴더 삭제 한 번으로 끝난다.
6. 앱 시작 시 `tmp/` 전체 삭제(비정상 종료 잔여물).

### 출력 프로토콜 (지금 도입, 구현 때 실측으로 확정)
- F6 파서는 명세의 표준 진행 줄(`[download]  42.0% of 50.00MiB at 3.10MiB/s ETA 00:37`)을 해석한다.
- 제목·재생목록 n/m 을 얻으려 마커 줄이 필요하다. [실측] yt-dlp README: `--print` 는 "Implies --quiet. Implies --simulate unless --no-simulate or later stages of WHEN are used". 그래서 마커를 쓰면 `--progress`(quiet 에서도 진행 표시) + `--progress-template "download:[download] %(progress._percent_str)s of %(progress._total_bytes_str)s at %(progress._speed_str)s ETA %(progress._eta_str)s"` 로 진행 줄을 표준 모양으로 고정하고, `--print "before_dl:[ytd-item] %(playlist_index)s/%(n_entries)s %(title)s"`·`--print "after_move:[ytd-file] %(filepath)s"` 를 더한다 [추정 — quiet 아래 ERROR 줄·후처리 줄이 그대로 나오는지, 템플릿 필드 이름은 implementer 가 Linux 실제 yt-dlp 로 확인. 다르면 반환].
- `[ytd-file]` 경로는 기록(F7)의 저장 경로·재생목록 폴더 판정에 쓴다.
- 단계 표시: `[Merger]`·`[ExtractAudio]`·`[EmbedThumbnail]`·`[Metadata]` 줄 → "변환 중".

### 종료 흐름 (지금 도입, desktop `lifecycle.rs` + engine)
- 창 닫기: `WindowEvent::CloseRequested` 에서 `prevent_close()` → engine 에 진행 중 여부 질의 → 있으면 `app:close-requested{running:true}` 이벤트 → TS 모달 → [종료] 면 `app_quit` 명령 → engine `shutdown()`(진행 항목 terminate 3초 + tmp 삭제, 도구 설치 중이면 staging 삭제) → `app.exit(0)`.
- ⌘Q: 기본 메뉴의 종료 동작에 기대지 않고 **앱 메뉴에 직접 만든 Quit 항목(⌘Q)** 이 같은 흐름을 탄다. `RunEvent::ExitRequested` 에서도 `prevent_exit()` 후 같은 흐름(이중 안전) [추정 — Tauri 2 macOS 에서 기본 ⌘Q 가 CloseRequested 를 거치지 않는 경우가 있어 직접 메뉴로 둠. macOS 수동 점검 항목].
- 강제 종료 여부·ms 는 `op=shutdown forced=… ms=…` 로그.

## 근거
- ④ PyInstaller 손자 종료: `yt-dlp_macos` 는 PyInstaller onefile — 부트로더 프로세스가 실제 파이썬 프로세스를 자식으로 띄우고, 그 아래에 ffmpeg·deno 가 붙는다 [추정, PyInstaller onefile 일반 구조]. 직계 자식만 kill 하면 파이썬·ffmpeg 가 남는다(Q2 위반). 새 프로세스 그룹은 자식·손자가 `setsid` 를 부르지 않는 한 전부 같은 그룹에 남으므로 `killpg` 한 번이 트리 전체에 닿는다 [추정 — ffmpeg·deno 가 setsid 를 부르지 않는다는 전제, Linux 테스트로 일부 확인 가능].
- SIGTERM 을 먼저 보내는 이유: onefile 부트로더는 SIGTERM 을 자식에 전달하고 끝나면 `$TMPDIR/_MEI*` 압축 해제 폴더를 지운다. 바로 SIGKILL 하면 그 폴더(수십 MB)가 남는다 [추정].
- `std::os::unix::process::CommandExt::process_group` 은 Rust 1.64 안정화 [추정], tokio `Command::process_group` 도 있음 [추정 — 버전은 구현 때 확인].
- `-P temp:` [실측] README 예시 `-P "temp:tmp"` 와 "put all temporary files in …" 주석.

## 검토한 대안
| 안 | 얻는 것 | 포기하는 것 |
|---|---|---|
| **프로세스 그룹 + killpg(채택)** | 표준 POSIX, macOS·Linux 같은 코드·Linux 에서 테스트 | 손자가 setsid 하면 빠짐(현재 도구들은 안 함 [추정]), 앱이 강제 종료(크래시)되면 그룹이 고아로 남음 |
| Tauri shell 플러그인 `Command` + `kill()` | 코드 적음 | 직계 자식만 종료 → Q2 위반, 웹뷰 권한 노출 |
| 자식 PID 트리 순회(`proc_listchildpids`/`/proc`) 후 개별 kill | setsid 한 손자까지 | OS 별 구현 2벌, 순회 중 새로 생긴 프로세스 누락 경쟁 |
| 크래시 고아 대비 pid 파일 + 시작 시 정리 | 앱 크래시 후에도 잔여 없음 | PID 재사용 오살 위험 → 실행 파일 경로 확인 필요. **도입 조건**: 수동 점검·사용자 보고에서 고아 프로세스가 확인되면 |
| 임시 파일을 `[download] Destination:` 줄에서 추적해 개별 삭제 | 저장 폴더 한 곳만 씀 | 조각·병합 전 파일 이름 규칙에 의존, 크래시 시 잔여 |
| `-P temp:` 를 저장 폴더 안 `.ytd-tmp/` 로 | 최종 이동이 같은 볼륨(rename) | 사용자 폴더에 숨김 폴더가 잠깐 생김. 앱데이터 위치는 외장 디스크 저장 시 복사 발생 — **도입 조건**: 외장 디스크 저장이 느리다는 보고 |

## 결과
- core `args.rs`·`progress.rs`·`failure.rs`·`ports.rs`, engine `download_job.rs`·`queue_runner.rs`, platform `process_unix.rs`, desktop `lifecycle.rs`.
- 로그: `item=<id> op=dl` span 안에 시작 인자(V4 비밀 값 마스킹), 종료 코드·신호·dur_ms, 실패 시 마지막 50줄.
- 수동 점검(macOS, F14 목록에 추가 제안): 건너뛰기 직후 `pgrep -f 'yt-dlp|ffmpeg|deno'` 결과 없음, ⌘Q·창 닫기 모두 모달, `$TMPDIR/_MEI*` 잔여 없음.

## 구현 확정 (2026-11-30 · s1_proto)
- 출력 프로토콜 상수는 `crates/core/src/args.rs` 의 pub 상수(ITEM_TAG·FILE_TAG·POST_TAG·PROGRESS_TEMPLATE·POST_TEMPLATE·ITEM_MARKER·FILE_MARKER)가 원본, progress.rs 가 import. 일치는 `tests/protocol.rs` 가 지킨다.
- 변환 단계: `--progress-template "postprocess:[ytd-post] %(progress.status)s %(progress.postprocessor)s"` → Stage::Converting. MetadataParser 는 다운로드 전에 돌므로 제외. MoveFiles 등도 잠깐 변환 중으로 보일 수 있음 [추정].
- 구조화 폴더: ytd_uploader·ytd_playlist 복사본에 파일명과 같은 대체 규칙, 폴더 단계별 `.255B`. 재생목록 아닌 항목의 `//` 는 engine 이 경로 정규화.
- queue:drained 는 큐가 비지 않음→빔 전이 때 판정, 직전 이후 완료·실패 0 이면 생략(F8 변경).

## 구현 확정 (2026-11-30 · s3_marker)
- ITEM 마커: `before_dl:[ytd-item] %(playlist_index)s/%(n_entries)s %(playlist_title|)s<TAB>%(title)s`. 재생목록 항목 제목은 playlist_title, 없으면 영상 제목.
- `--ignore-errors` 는 넣지 않는다(메인 결정): yt-dlp 기본 ignoreerrors=only_download 로 재생목록은 이미 계속 진행, -i 는 자막·후처리 실패를 성공으로 바꿔 F5 와 어긋남.
- Partial 의 N 은 마커의 n_entries(전체 수) 기준(추출 단계 실패는 마커가 안 찍힘).

## 점검 (2026-11-30 · 4단계 끝, 커밋 531fa14, architect)
- [실측] 결과 절 "시작 인자(V4 비밀 값 마스킹)" 미구현: engine `download_job.rs` 가 `?args` 를 그대로 로그. 마스킹 함수가 core 에 없다 → baseline 점검 표(심각도 중).
- [실측] 실패 시 마지막 50줄을 `tail=%…join("\n")` 한 필드로 기록 → 한 줄 key=value(D9)와 어긋남 [추정: 파일에 여러 줄로 찍힘].
- [실측] 시작 시 `tmp/`·`bin/.staging/` 청소, shutdown 의 staging 청소는 engine `lib.rs` 에 있다(설계대로).
- 5단계 실제 동작 점검(Linux)에서 확인할 [추정] 항목: quiet 아래 ERROR·후처리 줄 출력, `has already been downloaded` 판정, PyInstaller 손자 그룹 종료, `_MEI*` 잔여. 하네스 위치 제안은 baseline 점검 절.
