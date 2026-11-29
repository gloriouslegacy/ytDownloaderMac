# ytDownloader Mac 기능명세

요구사항: docs/requirements/mac-app.md. 작성 2026-11-29 (메인). 화면 칸은 prototype 승인(2026-11-30)으로 확정, 인터페이스·배치 칸은 구조 결정(2026-11-30 확정)으로 보강.
공통 예외(2026-11-30 사용자 승인): 화면이 시작 데이터(bootstrap)를 받지 못하면 창 가운데 "앱을 준비하지 못했어요. 다시 시도하거나 앱을 다시 열어 주세요" + [다시 시도](bootstrap 재요청). 메인 창 옵션 행의 설정 거부(F9 예외 문구)는 메인 창에서 토스트로 표시(메인 결정).
공통 용어: **앱 데이터 폴더** = `~/Library/Application Support/<번들 ID>/`. **도구** = yt-dlp, ffmpeg, ffprobe, deno(yt-dlp 의 JS 런타임). **항목** = 큐의 한 줄(URL 1개 + 고정된 옵션).

## F1 도구 설치 (첫 실행)
조건: S1-1~5, C1, C3, V3
입력: 앱 시작 시 앱 데이터 폴더 `bin/` 안 도구 존재·실행 가능 여부(자동, 사용자 입력 없음). CPU 아키텍처(arm64/x86_64).
출력: 도구 4개가 `bin/` 에 실행 권한(0755)으로 존재. 화면 상단 배너에 도구별 진행률(%) → 완료 시 배너에 "준비 완료" 3초 표시 후 사라짐. 각 도구 버전 문자열을 설정의 도구 탭에 표시.
예시: 첫 실행, 네트워크 정상 → 배너 "도구 준비 중 yt-dlp 100% · ffmpeg 63%" → 완료 후 [큐에 추가] 활성. / 예외: 오프라인 → 배너 "도구를 받지 못했어요: 네트워크 연결 실패" + [재시도], [큐에 추가] 비활성.
예외: 네트워크 실패 / HTTP 4xx·5xx / 체크섬 불일치(배포처가 SHA-256 체크섬을 제공하는 도구만 검증, 사유 "파일 검증 실패") / 압축 해제 실패 / 받은 파일이 실행되지 않음(버전 확인 실패) / 쓰기 권한 없음 → 받다 만 파일 삭제, 배너에 사유 한 줄 + [재시도]. 도구 하나라도 없으면 [큐에 추가] 비활성. 실패해도 앱은 종료하지 않는다.
상태 변화: 앱 데이터 폴더 `bin/` 에 파일 생성, 외부 HTTP 다운로드, 받은 파일의 quarantine 속성 제거, 성공 시 yt-dlp 마지막 확인 시각 기록(F2).
가정: yt-dlp 는 공식 `yt-dlp_macos`(universal), deno 는 공식 GitHub 릴리스(arm64/x86_64 zip)를 쓴다. ffmpeg/ffprobe 의 arm64·x86_64 정적 빌드 배포처, quarantine 제거·ad-hoc 서명 필요 여부는 구조 결정에서 확인·확정한다.
화면: prototype/main.html `banner-setup`·`setup-progress`·`setup-fail`·`btn-setup-retry`·`btn-enqueue`(비활성), settings.html `tool-ytdlp-version`·`tool-ffmpeg-version`·`tool-deno-version`·`tool-install-path`
완료 기준: 도구가 없는 상태로 시작하면 4개가 설치되고 각 도구의 버전 확인 명령이 성공한다. 네트워크 실패를 흉내 내면 [재시도] 가 보이고 받다 만 파일이 남지 않는다.
인터페이스: engine `Engine::tools_install` · core `tools::sources` · platform `ReqwestHttp`·`unzip_single`·`remove_quarantine` · 이벤트 tools:* (docs/design/tools-provisioning.md)
배치: core tools / engine tool_manager / platform http·archive·os_macos / ui banners · ~600
테스트: T1.1 도구 없음 → 설치 후 4개 존재·실행 권한 / T1.2 다운로드 중 실패 → 부분 파일 없음·오류 상태 반환 / T1.3 CPU 별 다운로드 URL 선택 / T1.4 이미 설치돼 있으면 다운로드 안 함 / T1.5 체크섬 불일치 → 파일 삭제·오류

## F2 도구 업데이트
조건: S2-1~5, C3
입력: ① 앱 시작 시 yt-dlp 자동 확인 1회(마지막 확인 시각 후 24시간 지났을 때만. 실행 중 주기 확인 없음. 확인 중 큐에 항목이 생겨 교체하지 못하면 시각을 갱신하지 않아 다음 시작 때 다시 확인) ② 설정 도구 탭 [지금 업데이트](yt-dlp) / [업데이트](ffmpeg·ffprobe·deno 함께). 대상 도구가 없으면 [업데이트]가 설치(F1 과 같은 절차)한다.
출력: 새 버전이면 교체 후 새 버전 문자열 표시, 이미 최신이면 "최신 버전이에요", 마지막 확인 시각 갱신.
예시: yt-dlp 2026.10.01 설치, 최신 2026.11.20 → 교체, 도구 탭 "yt-dlp 2026.11.20 · 방금 확인". / 예외: 큐에 진행·대기 항목이 있음 → 도구 탭 업데이트 버튼 비활성 + 툴팁 "다운로드 중엔 업데이트할 수 없어요".
예외: 네트워크·검증 실패 → 기존 도구 유지(새 파일은 임시 이름으로 받아 검증 — 체크섬 제공 시 일치 + 버전 명령 성공 — 통과 시에만 교체), 수동 업데이트면 사유 표시, 자동이면 로그에만.
상태 변화: `bin/` 도구 교체, 확인 성공(최신이거나 교체 완료) 시에만 설정 파일의 마지막 확인 시각 갱신(F1 첫 설치 성공 때도 갱신), 외부 HTTP. 교체 중엔 [큐에 추가] 비활성(교체가 끝나면 다시 활성).
화면: prototype/settings.html `btn-update-ytdlp`·`tool-ytdlp-checked`·`btn-update-ffmpeg`·`tools-busy-note`
완료 기준: 교체 중 실패해도 기존 도구가 그대로 실행된다. 24시간 안 재시작에선 확인 요청을 보내지 않는다. 큐에 진행·대기 항목이 있으면 교체하지 않는다.
인터페이스: engine `Engine::tools_update`·자동 확인 · core `tools::due_for_check`·`version`
배치: engine tool_manager / core tools·version / ui settings/tools · ~200
테스트: T2.1 검증 실패 시 기존 파일 유지 / T2.2 24시간 판정(23h 확인 안 함, 25h 확인) / T2.3 큐 진행 중 교체 거부

## F3 URL 입력과 큐 추가
조건: S3-1~5, C6, C7, V1
입력: URL 입력창 텍스트(여러 줄, 줄마다 URL 1개, 앞뒤 공백 제거, 빈 줄 무시) — [붙여넣기](클립보드 텍스트를 입력창 끝에 줄 단위로 덧붙임), 드래그앤드롭(텍스트·URL 드롭을 같은 방식으로 덧붙임). 포맷: 최고화질 / 1080p / 720p / 480p (mp4) / mp3 / 오디오 원본 / FLAC, 기본값은 설정 F9 의 기본 포맷. [큐에 추가] 클릭 시점의 옵션: 저장 폴더, 자막(켬/끔·언어·형식), 썸네일, 구조화 폴더, 최대 N(1~999), 단일 영상만.
출력: 유효한 줄마다 큐 끝에 항목 1개(상태 대기, 포맷 배지, 제목 자리에 URL). 추가된 줄은 입력창에서 지우고 유효하지 않은 줄만 남긴다.
예시: 입력 "https://youtu.be/abc\n\nhttps://www.youtube.com/@chan" + mp3 → 항목 2개(둘 다 mp3, 두 번째는 채널). / 예외: "hello" 한 줄 섞임 → 그 줄은 남고 경고 "URL 이 아닌 줄 1개는 추가하지 않았어요".
예외: 빈 입력 → 버튼 비활성. http/https 스킴이 아닌 줄 → 추가하지 않고 경고(위 문구, 개수 포함). 도구 미설치(F1)·도구 교체 중(F2) → 버튼 비활성. 저장 폴더 없음·쓰기 불가 → 추가하지 않고 배너 "저장 폴더에 쓸 수 없어요: <경로>". 같은 URL·같은 포맷이 대기/진행 중이거나 한 번에 넣은 입력 안에 두 번 이상 → 하나만 추가(같은 URL = 앞뒤 공백 제거 후 문자열 일치, 정규화하지 않음), 경고 "이미 큐에 있는 URL 1개는 건너뛰었어요"(개수 포함), 중복 줄은 입력창에서 지움. 빈 줄을 뺀 10,000줄 초과 → 앞 10,000줄만 처리, 나머지는 입력창에 남기고 경고 "한 번에 10,000줄까지 추가돼요. 나머지 N줄은 입력창에 남겼어요". 한 줄 8,192바이트 초과·공백·제어문자 포함 줄은 URL 아님으로 처리.
[변경 2026-11-30 · 원인: 경계값 · spec-reviewer 예측: 없음] 입력 상한·줄 길이 상한 추가(사용자 승인)
상태 변화: 메모리 큐에 항목 추가(앱 종료 시 사라짐). 메인 화면 옵션 값은 다음 실행용으로 저장(F9).
화면: prototype/main.html `drop-zone`·`url-input`·`btn-paste`·`format-select`·`btn-enqueue`·`url-warning`·`save-path`·`btn-change-folder`·`options-panel`·`opt-subs`·`opt-subs-lang`·`opt-subs-format`·`subs-audio-note`·`opt-thumbnail`·`opt-structured`·`opt-max-n`·`opt-single-only`·`banner-folder`
완료 기준: 큐 실행 중에도 추가가 되고, 추가 후 옵션을 바꿔도 이미 들어간 항목의 옵션은 바뀌지 않는다. URL 아님·저장 폴더 쓰기 불가·중복 3종이 각 문구로 표시되고, 빈 입력·도구 미설치면 버튼이 비활성이다.
인터페이스: engine `Engine::enqueue(text, format)` · core `intake::parse` · platform `check_writable`
배치: core intake / engine queue_runner / platform fs_check / ui input · ~330
테스트: T3.1 여러 줄 파싱(공백·빈 줄·잘못된 줄) / T3.2 옵션 스냅샷 불변 / T3.3 중복 판정 / T3.4 음원 포맷이면 자막 옵션 꺼진 채 고정

## F4 큐 실행
조건: S4-1~5, Q1, Q2
입력: 큐의 대기 항목(자동 시작 — 대기 항목이 생기면 진행 중 항목이 없을 때 바로 시작). 사용자 조작: 행 [건너뛰기](진행 중) / [재시도](실패·건너뜀) / [삭제](대기) / 툴바 [전체 중지](중지 상태에선 [재개]로 바뀜) / [완료 항목 지우기].
출력: 항목 상태 전이 대기 → 진행 → 완료|실패|건너뜀. 실패 사유 한 줄: yt-dlp 의 마지막 `ERROR:` 줄(후처리 실패는 `Postprocessing:` 줄 포함)을 아래 표에서 위부터 대소문자 무시 부분 일치로 찾아 첫 일치 문구를 쓴다 — ① `Private video` 또는 `Video unavailable` → "영상을 볼 수 없음: <원문>" ② `Sign in to confirm` 또는 `age-restricted` → "로그인이 필요한 영상이에요" ③ `No space left` → "디스크 공간이 부족해요" ④ `Postprocessing` 또는 `ffmpeg` → "변환 실패" ⑤ 일치 없음 → `ERROR:` 뒤 원문. 재생목록·채널 항목은 1항목 = 여러 파일이며, 메타 정보를 받으면 제목을 영상·재생목록 제목으로 바꾼다. 하위 영상 일부가 실패하면 항목은 실패, 사유에 "N개 중 M개 실패". 툴바 요약 "N개 대기 · N개 진행 · N개 실패".
예시: `ERROR: [youtube] abc: Private video. Sign in if you've been granted access` → ①이 먼저라 "영상을 볼 수 없음: …". 항목 3개, 2번이 "Video unavailable" → 1 완료, 2 실패(사유 "영상을 볼 수 없음: Video unavailable"), 3 자동 시작·완료. / 예외: 진행 중 [전체 중지] → 현재 항목 건너뜀, 나머지 대기 그대로, 자동 시작 멈춤. 툴바 [재개]를 누르면 다시 자동 시작(새로 [큐에 추가]해도 중지 상태 유지).
예외: yt-dlp 비정상 종료 → 그 항목 실패 + 다음 진행. 도구 실행 파일 없음 → 항목 실패 "도구가 없어요. 설정 > 도구에서 [업데이트]를 눌러 주세요" + 큐는 [전체 중지]와 같은 중지 상태. 건너뛰기·중지 시 해당 프로세스 트리 전부 종료, 그 항목의 임시 파일(.part 등) 삭제.
상태 변화: yt-dlp 자식 프로세스 실행·종료, 저장 폴더에 파일 생성, 끝난 항목은 기록(F7)에 추가.
화면: prototype/main.html `tab-queue`·`queue-list`·`queue-summary`·`btn-stop-all`·`btn-resume`·`btn-clear-done`, 예시 행 `q-running`·`q-waiting-*`·`q-done`·`q-skipped`·`q-failed`
완료 기준: 동시에 진행 중인 항목은 최대 1개다. 실패 뒤 다음 항목이 자동으로 시작된다. 건너뛰기·중지·실패 후 yt-dlp·ffmpeg·deno 프로세스가 남지 않는다. 실패 사유 매핑 ①~⑤가 예시대로 나온다. 다운로드 중에도 UI 입력이 막히지 않는다.
인터페이스: engine queue 명령(skip/retry/remove/stop_all/resume/clear_done) · core `Queue::apply`·`failure::map` · platform `UnixProcessRunner` (docs/design/process-control.md)
배치: core queue·failure / engine queue_runner·download_job / platform process_unix / ui queue · ~850
테스트: T4.1 상태 전이(가짜 실행기로 성공·실패·건너뜀) / T4.2 실패 후 다음 시작 / T4.3 전체 중지 후 자동 시작 멈춤 / T4.4 재시도는 같은 고정 옵션으로 큐 끝에 다시 대기 / T4.5 실패 사유 매핑 ①~⑤·우선순위

## F5 다운로드 결과물 규칙
조건: S5-1~5, C6, C7, V1, V4
입력: 항목의 URL과 고정 옵션(F3).
출력(파일):
- 파일명 `제목 [화질].확장자` — 화질 표기: 최고화질 `best`, `1080p`/`720p`/`480p`, mp3 `mp3`, 오디오 원본 `audio`, FLAC `flac`. `/`·`:`·제어문자는 `_` 로 대체, 파일명은 255바이트를 넘지 않게 제목을 자른다.
- 포맷별 기대 선택(yt-dlp 형식 선택자 기준, 이 표가 판정 기준):

| 포맷 | 선택 | 후처리 |
|---|---|---|
| 최고화질 | `bv*+ba/b` | mp4 병합 |
| 1080p/720p/480p (H) | `bv*[height<=H][vcodec^=avc1]+ba[acodec^=mp4a]/bv*[height<=H]+ba/b[height<=H]` | mp4 병합 |
| mp3 | `ba/b` | 오디오 추출 mp3, 품질 0(V0), 썸네일 커버 삽입, 메타데이터 삽입 |
| 오디오 원본 | `ba/b` | 오디오 추출, 재인코딩 없음 |
| FLAC | `ba/b` | 오디오 추출 flac |

- 모든 실행에 deno 를 JS 런타임으로, ffmpeg 위치를 앱 데이터 폴더 `bin/` 으로 지정.
- 자막(켬, 영상 포맷만): 직접 자막 우선, 없으면 자동 생성 자막. `제목 [화질].<언어>.<형식>` 별도 파일, 형식 srt|vtt. 그 언어 자막이 둘 다 없으면 자막 없이 성공.
- 썸네일(켬): 결과 파일 옆에 이미지 파일로 저장(음원 포맷도 같음. mp3 커버 삽입은 썸네일 옵션과 무관하게 항상).
- 구조화 폴더(켬): `저장폴더/업로더/재생목록/파일`(재생목록이 아니면 재생목록 단계 생략). 가정: 채널 URL 은 yt-dlp 가 재생목록으로 다뤄 재생목록 단계에 채널 탭 이름이 들어간다 — 구현 때 실측, 다르면 반환.
- 재생목록·채널 URL: yt-dlp 기본 순서(채널은 최신 업로드순, 재생목록은 목록 순서)로 앞에서 N 개. 단일 영상만(켬)은 영상+재생목록 파라미터가 함께 있는 URL 에서 영상 하나만 받게 하고, 순수 재생목록·채널 URL 에는 영향 없음.
- 같은 경로에 파일이 이미 있으면 그 파일은 다시 받지 않는다. 단일 영상 항목은 완료 "이미 있음", 재생목록 항목은 받은 것과 건너뛴 것을 합쳐 완료.
예시: `https://youtu.be/abc`(제목 "Lo-fi Mix", 1080p 존재), 1080p, 자막 ko srt → `~/Downloads/Lo-fi Mix [1080p].mp4`, `~/Downloads/Lo-fi Mix [1080p].ko.srt`. / 예외: 같은 항목 다시 실행 → 파일 그대로, 상태 완료 "이미 있음".
예외: 병합·변환 실패, 디스크 공간 부족, 로그인 필요·연령 제한 → 항목 실패, 사유 문구는 F4 매핑(쿠키 지원은 V4, 이번 범위 밖). 실패 시 중간 파일 삭제.
상태 변화: 저장 폴더(·하위 폴더) 파일 생성.
완료 기준: 7개 포맷 각각에 대해 yt-dlp 에 넘기는 인자가 위 표·규칙과 일치한다(인자 생성 단위 테스트). 실제 다운로드 확인은 최종 수동 점검 목록에 둔다.
인터페이스: core `args::build`
배치: core args·format·options · ~280
테스트: T5.1 포맷 7종 인자(표 대조) / T5.2 파일명 템플릿·화질 표기·대체 문자 / T5.3 자막은 영상만·자동 자막 인자 / T5.4 구조화 폴더 경로 / T5.5 최대 N·단일 영상만 인자 / T5.6 deno·ffmpeg 위치 인자

## F6 진행 표시와 로그
조건: S6-1~5, Q1
입력: 진행 중 항목의 yt-dlp 표준출력·표준오류 줄.
출력: 항목 행에 진행 바, `42% · 3.1MB/s · 남은 0:37`, 재생목록·채널이면 `2/5`. 단계 표시(다운로드 중 / 변환 중). 하단 로그 패널(기본 접힘)에 원문 줄 누적, [복사].
예시: 줄 `[download]  42.0% of 50.00MiB at 3.10MiB/s ETA 00:37` → 42%, 3.1MB/s, 남은 0:37. / 예외: 해석 못 하는 줄 `[youtube] abc: Downloading webpage` → 진행 값 그대로, 로그에만 추가.
예외: 진행 줄이 없으면 바를 불확정(움직이는) 상태로. 속도 표기는 값은 그대로 두고 단위만 KiB→KB, MiB→MB, GiB→GB 로, 소수 1자리. 남은 시간은 1시간 미만 `m:ss`, 이상 `h:mm:ss`, `Unknown` 이면 남은 시간 부분 생략. 로그는 최근 5,000줄만 유지(초과 시 앞부분 삭제).
상태 변화: 없음(메모리만).
화면: prototype/main.html `q-running`(진행 바·수치·n/m), `log-panel`·`log-text`·`btn-copy-log`
완료 기준: 진행 줄 예시들이 올바른 수치로 해석되고, 해석 실패 줄이 UI 를 멈추지 않는다.
인터페이스: core `progress::parse_line` · 이벤트 item:progress·log
배치: core progress / ui queue·log·logbuf·format · ~300
테스트: T6.1 진행 줄 파싱(%, 속도 단위 KiB/MiB/GiB, ETA, 재생목록 n/m) / T6.2 이상한 줄 무시 / T6.3 로그 5,000줄 상한

## F7 다운로드 기록
조건: S7-1~5, Q3
입력: 끝난 항목(완료·실패. 건너뜀은 기록 안 함). 사용자 조작: 행 [파인더에서 보기] / [다시 큐에] / [삭제], [전체 삭제](확인창).
출력: 기록 탭 목록(최신이 위): 제목, URL, 포맷, 완료 시각(로컬 시각), 결과(성공/실패), 저장 경로. 최대 500개. 재생목록·채널 항목의 저장 경로는 파일들이 저장된 폴더이고, [파인더에서 보기]·"파일을 찾을 수 없음" 판정도 그 폴더 기준.
예시: 501번째 기록 추가 → 가장 오래된 1개 삭제, 목록 500개. / 예외: [파인더에서 보기] 했는데 파일이 옮겨짐 → 행에 "파일을 찾을 수 없음", 파인더 열지 않음.
예외: 기록 파일 손상·읽기 실패 → 빈 기록으로 시작, 손상 파일은 `history.json.bak` 으로 남김, 로그에 기록. [다시 큐에] → 그 기록의 URL·포맷과 현재 옵션으로 F3 추가 규칙 적용.
상태 변화: 앱 데이터 폴더 `history.json` 쓰기. 삭제는 기록만, 다운로드 파일은 건드리지 않음. 저장 실패 → 창 하단 토스트 "기록을 저장하지 못했어요" 4초, 화면의 기록은 앱 종료 전까지 유지.
[변경 2026-11-30 · 원인: 모호 · spec-reviewer 예측: 없음] 저장 실패 표시 추가(사용자 승인)
화면: prototype/main.html `tab-history`·`history-list`·`history-note`·`btn-history-clear`·`h-missing`
완료 기준: 재시작 후에도 기록이 유지되고 500개 상한을 지키며 손상 파일로도 앱이 뜬다.
인터페이스: engine `Engine::history_*` · core `history::push` · platform `JsonFileStore`
배치: core history / engine history_service / platform store / ui history · ~420
테스트: T7.1 500개 상한 / T7.2 손상 파일 → 빈 기록 + .bak / T7.3 삭제가 파일을 안 지움

## F8 완료 알림
조건: S8-1~5
입력: 알림 설정(F9, 기본 켬), 이벤트: 항목 완료 / 항목 실패 / 큐 전체 종료(대기·진행 0).
출력: macOS 알림 — 완료 "다운로드 완료: <제목>", 실패 "다운로드 실패: <제목>", 큐 종료 "모든 다운로드가 끝났어요 (완료 N · 실패 N)" — 직전 큐 종료 이후 완료·실패가 둘 다 0이면(건너뛰기·중지만 한 경우) 큐 종료 알림은 보내지 않는다. 앱이 앞에 있어도 보낸다.
[변경 2026-11-30 · 원인: 경계값 · spec-reviewer 예측: 없음] 완료·실패 0 이면 큐 종료 알림 생략(사용자 승인)
예시: 항목 2개 완료 → 알림 2개 + 큐 종료 알림 1개. / 예외: 알림 설정 끔 → 항목 2개가 완료돼도 알림 없음.
예외: 알림 끔 → 보내지 않음. 알림 권한 거부는 앱이 알아낼 수 없으므로(Tauri 알림 플러그인이 항상 허용 반환) 별도 처리하지 않고, 설정 일반 탭에 항상 "알림이 안 보이면 시스템 설정 > 알림에서 허용해 주세요"를 표시한다. 큐에 항목 10개 이상 연속 완료 시에도 항목 알림은 보낸다(묶지 않음).
상태 변화: OS 알림 센터 호출. 첫 알림 때 권한 요청.
화면: prototype/settings.html `set-notify`·`notify-denied-note`(항상 표시). main.html `toast` 는 쓰지 않음
완료 기준: 3종 이벤트에 맞는 문구로 알림이 나가고 설정 끔이면 나가지 않는다. 설정 일반 탭에 허용 안내가 항상 보인다.
[변경 2026-11-30 · 원인: 외부 동작 · spec-reviewer 예측: 있음] 권한 거부 감지·토스트 대체 제거(사용자 승인)
인터페이스: ui `notify.ts` (이벤트 item:finished·queue:drained 수신)
배치: ui notify · ~70
테스트: T8.1 이벤트별 문구 / T8.2 끔이면 미발송(가짜 알림기)

## F9 설정
조건: S9-1~5, Q3
입력(키 · 기본값): 저장 폴더 `~/Downloads` · 기본 포맷 최고화질 mp4 · 자막 끔 / 언어 `ko`(영문자·하이픈 2~10자) / 형식 srt(srt|vtt) · 썸네일 끔 · 구조화 폴더 끔 · 최대 N 5(1~999) · 단일 영상만 끔 · 언어 ko(ko|en) · 테마 시스템(시스템|라이트|다크) · 알림 켬 · yt-dlp 마지막 확인 시각 없음.
메인 화면 옵션은 설정 '다운로드 기본값' 과 같은 값이다(어느 쪽에서 바꿔도 같은 값, 즉시 저장).
출력: 앱 데이터 폴더 `settings.json`. 변경 즉시 저장, 재시작 후 유지.
예시: 최대 N 을 20 으로 → 재시작 후 20. / 예외: 최대 N 에 0 입력 → 저장 안 하고 입력칸 아래 "1~999 사이로 입력해 주세요".
예외: 범위 밖 값 → 저장 거부 + 입력칸 문구. 설정 파일 손상(JSON 파싱 실패)·없음 → 전부 기본값으로 시작, 손상 파일은 `settings.json.bak`. 파싱은 되는데 일부 키가 없거나 목록·범위 밖 → 그 키만 기본값, 나머지 유지, .bak 없음. [변경]으로 고른 폴더가 쓰기 불가 → 저장 안 하고 "이 폴더에 쓸 수 없어요".
상태 변화: `settings.json` 쓰기. 저장 실패 → 창 하단 토스트 "설정을 저장하지 못했어요" 4초, 설정은 이전 값 유지.
[변경 2026-11-30 · 원인: 모호 · spec-reviewer 예측: 없음] 저장 실패 표시 추가(사용자 승인)
화면: prototype/settings.html `set-language`·`set-theme`·`set-notify`·`set-save-path`·`set-default-format`·`set-subs*`·`set-thumbnail`·`set-structured`·`set-max-n`·`set-single-only`
완료 기준: 모든 키가 재시작 후 유지되고, 손상 파일·범위 밖 값에서 기본값·거부가 동작한다.
인터페이스: engine `Engine::settings_update` · core `settings::{validate, merge_defaults}`
배치: core settings / engine settings_service / ui settings · ~520
테스트: T9.1 기본값 / T9.2 왕복 저장 / T9.3 손상 파일 / T9.4 범위 검사

## F10 다국어
조건: S9-2
입력: 설정 언어 ko|en(기본 ko).
출력: 화면 문구·오류 문구·알림 문구가 선택 언어로. 바꾸면 재시작 없이 즉시 반영.
예시: en 선택 → [큐에 추가] 가 [Add to Queue]. / 예외: 번역 키 누락 → ko 문구로 표시, 로그에 키 이름.
예외: 위 누락 처리 외 없음.
상태 변화: 설정 저장(F9).
화면: prototype/settings.html `set-language`
완료 기준: ko·en 문구 목록의 키 집합이 같다(테스트로 검사). 언어 변경 즉시 반영.
인터페이스: ui `i18n` t(key)
배치: ui i18n · ~360
테스트: T10.1 ko/en 키 집합 일치 / T10.2 누락 키 ko 대체

## F11 테마
조건: S9-2
입력: 설정 테마 시스템|라이트|다크(기본 시스템).
출력: 시스템이면 macOS 외관 설정을 따라 실시간 전환, 라이트·다크는 고정.
예시: 시스템 + macOS 다크 → 다크 화면, macOS 를 라이트로 바꾸면 재시작 없이 라이트. / 예외: settings.json 의 테마 값이 "blue" → 시스템으로(F9 키 단위 대체).
예외: 저장 값이 목록 밖 → 시스템으로(F9 규칙).
상태 변화: 설정 저장(F9).
화면: prototype/settings.html `set-theme`
완료 기준: 세 값 모두 즉시 반영된다.
인터페이스: ui `theme.ts`
배치: ui theme · ~50
테스트: T11.1 값 → 적용 테마 결정(시스템 값 주입)

## F12 앱 새 버전 확인
조건: S10-1~5, C4
입력: 앱 시작 시 GitHub 저장소 gloriouslegacy/ytDownloaderMac 의 Releases 최신 릴리스 태그(1회), 설정 정보 탭 [업데이트 확인].
출력: 최신 > 현재(semver 비교, `v` 접두 허용)이면 배너 "새 버전 vX.Y.Z 있음" + [릴리스 페이지 열기](기본 브라우저). 수동 확인에서 최신이면 "최신 버전이에요".
예시: 현재 1.0.0, 최신 v1.2.0 → 배너. / 예외: 오프라인 → 시작 시엔 조용히 로그만, 수동이면 "업데이트를 확인하지 못했어요".
예외: 태그가 semver 아님·프리릴리스 → 무시. 자동 설치는 하지 않는다.
상태 변화: 외부 HTTP 1회, 브라우저 열기.
화면: prototype/main.html `banner-update`·`btn-open-release`, settings.html `about-version`·`btn-check-update`·`check-update-result`
완료 기준: 버전 비교가 맞고 실패해도 시작 흐름을 막지 않는다.
인터페이스: engine `Engine::check_app_update` · core `version::is_newer`
배치: core version / engine update_check · ~140
테스트: T12.1 버전 비교(1.0.0<1.2.0, v 접두, 1.10.0>1.9.0) / T12.2 프리릴리스 무시 / T12.3 실패 시 오류 반환만

## F13 종료 확인
조건: S11-1~5, Q2
입력: 창 닫기 또는 ⌘Q, 진행 중 항목 유무.
출력: 진행 중이면 모달 "다운로드 중이에요. 종료할까요?" [취소] [종료]. 진행 중이 아니면 바로 종료(대기 항목만 있으면 확인 없이 종료).
예시: 진행 1개 + [종료] → 프로세스 정리·임시 파일 삭제 후 종료. / 예외: [취소] → 다운로드 계속.
예외: 프로세스 종료가 3초 안에 안 끝나면 강제 종료 후 앱 종료. 도구 설치·교체(F1·F2) 중 종료는 확인 없이 중단, 받다 만 파일 삭제(다음 시작 때 F1 이 다시 설치).
상태 변화: 자식 프로세스 종료, 임시 파일 삭제.
화면: prototype/main.html `quit-modal`·`btn-quit-cancel`·`btn-quit-confirm`
완료 기준: 종료 후 yt-dlp·ffmpeg·deno 프로세스가 남지 않는다.
인터페이스: src-tauri `lifecycle` · engine `Engine::shutdown`
배치: src-tauri lifecycle / engine shutdown · ~180
테스트: T13.1 진행 중 판정에 따른 모달 여부 / T13.2 종료 시 정리 호출

## F14 릴리스 빌드
조건: C1, C4, C5
입력: `v*` 태그 푸시(또는 수동 실행) — 구현 완료 뒤 최종 1회.
출력: GitHub Release 에 universal `.dmg`(서명·공증 없음), 릴리스 노트와 README 에 첫 실행 안내(macOS 15+: 시스템 설정 > 개인정보 보호 및 보안 > '그래도 열기' / macOS 14 이하: 우클릭→열기).
예시: 태그 v1.0.0 → Release v1.0.0 에 `ytDownloader_1.0.0_universal.dmg`. / 예외: 빌드 실패 → Release 만들지 않음, 워크플로 실패.
예외: 위와 같음.
상태 변화: GitHub Release 생성.
완료 기준: 워크플로 1회 실행으로 dmg 가 올라가고, 그 dmg 를 Apple Silicon·Intel Mac 에서 열 수 있다(수동 확인).
인터페이스: .github/workflows/release.yml · src-tauri/tauri.conf.json
배치: 레포 · ~120
테스트: T14.1 워크플로 성공(최종 1회) / 수동 점검 목록: 포맷 7종 실제 다운로드, 알림, 종료 정리

## 변경 위험 (spec-reviewer 2026-11-29)
F1/F2/F5 가정 높음 yt-dlp 의 YouTube 처리에 외부 JS 런타임 필요 → 사용자 답: deno 자동 설치, 도구 4개로 반영
F1/F2 가정 높음 ffmpeg/ffprobe 의 arm64·x86_64 배포처·체크섬 미정 → 구조 결정(architect)에서 확인·확정
F5 출력 높음 VP9/AV1 병합 시 QuickTime 비호환 → 사용자 답: 1080p 이하 H.264+AAC 우선, 최고화질은 화질 우선
F14 출력 높음 macOS 15 에서 우클릭 우회 제거 → 안내 문구 버전별로 수정(메인 결정)
F1 상태 변화 중간 quarantine·ad-hoc 서명 필요 여부 → 구조 결정에서 확인
F4/F13 예외 중간 yt-dlp_macos(PyInstaller) 손자 프로세스까지 종료 → 구조 결정에서 방식 확정
F3/F4/F5/F7/F8 출력 중간 재생목록 항목 1개 = 파일 N개 → F4·F5 에 제목·완료·실패 규칙 명시(메인 결정)
F5 출력 중간 순서·단일 영상만·자동 자막 경계 → 사용자 답(자동 자막) + yt-dlp 기본 순서·순수 재생목록 영향 없음(메인 결정)
F4/F5 출력 중간 ERROR 문구 매핑 → F4 에 매핑 규칙·원문 대체 명시(메인 결정)
F2/F3/F4 예외 중간 도구 교체와 큐 추가 순서 → 교체 중 [큐에 추가] 비활성(메인 결정)
F3 입력 중간 Tauri 웹뷰 드롭·클립보드 → 구조 결정에서 확인
F8 예외 중간 서명 없는 앱의 알림 권한 → 구조 결정에서 확인, 실패 시 토스트 대체가 F8 에 있음
F3/F9 예외 중간 ~/Downloads TCC 재질문 → 구조 결정에서 확인
F12 입력 중간 릴리스 저장소 → 사용자 답: gloriouslegacy/ytDownloaderMac
F14 조건 중간 CI 최종 1회라 macOS 전용 코드가 늦게 컴파일됨 → 사용자 지시(C5) 유지, Linux 에서 macOS 타깃 cargo check 가능 여부를 구조 결정에서 확인
F2 입력 중간(재검토) 자동 확인 중 큐 추가로 교체 거부 시 시각 처리 → 갱신 안 함, 다음 시작에 재확인(메인 결정)
F3 예외 중간(재검토) 중복 URL 기준 → 문자열 일치, 정규화 없음(메인 결정)
F5 출력 중간(재검토) 채널 URL 의 구조화 폴더 깊이 → F5 가정 칸, 구현 때 실측

[변경 2026-11-30 · 원인: 기타 · spec-reviewer 예측: 없음] 화면 문구 말투를 "~어요/~해 주세요" 체로 통일(최신 버전·종료 확인·알림 허용·범위 입력·도구 업데이트 안내 5곳) · 메인 결정(C8 화면 구성 위임 범위)
