# 구조 색인 (확정 2026-11-30 · 근거 docs/design/baseline.md)

의존은 아래 방향 한쪽만: `src` →(IPC)→ `src-tauri` → `crates/engine`·`crates/platform` → `crates/core`. engine 과 platform 은 서로 모른다(조립은 src-tauri).

| 모듈 | 역할 (무엇이 바뀔 때 수정되나) | 의존 |
|---|---|---|
| `crates/core` (ytd-core) | 순수 규칙: yt-dlp 인자(F5)·진행 줄(F6)·실패 사유(F4)·URL 줄·중복(F3)·큐 상태 머신(F4)·설정 검증(F9)·기록 상한(F7)·도구 소스 표·버전 비교(F1·F2·F12)·포트 trait·IPC DTO | 없음(serde·thiserror·semver·async-trait 만) |
| `crates/engine` (ytd-engine) | 유스케이스 흐름: 큐 액터·항목 실행·도구 설치/교체·설정/기록 저장·앱 업데이트 확인 | core |
| `crates/platform` (ytd-platform) | 실제 I/O: 프로세스 그룹 실행·종료, HTTP·체크섬, JSON 원자 쓰기, zip, quarantine, 쓰기 가능 검사, 시계 (OS 별 = V3) | core |
| `src-tauri` (ytd-desktop) | 조립 루트·Tauri 명령·이벤트 발행·창/메뉴/종료 흐름·로그 초기화·플러그인 권한 | core, engine, platform, tauri |
| `src` (ui) | 화면(메인·설정 창)·문구(ko/en)·테마·알림 발송·로그 패널 | src-tauri(명령·이벤트), Tauri 플러그인(`ipc.ts`·`native.ts` 만) |
| `prototype` | 버리는 목업(제품 코드가 import 안 함) | 없음 |
| `.github/workflows` | 릴리스 빌드 1개(F14) | — |

설계 문서: `design/baseline.md`(경계·규칙) · `design/tools-provisioning.md`(F1·F2) · `design/process-control.md`(F4·F5·F6·F13) · `design/ipc-and-platform.md`(명령·이벤트·권한·C5).
