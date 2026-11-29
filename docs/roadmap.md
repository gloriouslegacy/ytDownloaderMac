# 로드맵 (2026-11-30)

근거: docs/spec/mac-app.md(F1~F14) · docs/structure.md · docs/design/*.md. 단계 완료 기준 = 그 단계 F 들의 완료 기준(해당 모듈 범위). 발주 1건 = 완료 기준 1개 · 5파일 이하.

## 0단계 뼈대·검사 (레포 전역)
- 워크스페이스(Cargo.toml + 크레이트 4개 빈 lib/bin), package.json·tsconfig(strict)·vite.config.ts(root src, 멀티 페이지), npm 스크립트 test·typecheck·check:imports.
- D10 승인 검사 설정: cargo fmt --check · clippy -D warnings · tsc --noEmit · check:imports.
- C5 완화 실측: macOS 타깃 `cargo check`(core·engine·platform, desktop) 결과를 design/ipc-and-platform.md 에 기록.
- 완료: 빈 뼈대에서 위 검사·`cargo test`·`npm test` 가 모두 통과.

## 1단계 core 순수 규칙 (crates/core)
- F5 인자(args·format·options) · F6 진행 줄 · F4 실패 매핑·큐 상태 머신 · F3 intake · F9 설정 검증 · F7 기록 상한 · F12 버전 비교 · F1/F2 도구 소스 표·24h 판정 · ports·dto.
- 완료: T1.3·T2.2·T3.1~3.4·T4.1~4.5·T5.1~5.6·T6.1~6.2·T7.1·T9.1·T9.4·T12.1~12.2 가 core 테스트로 PASS.

## 2단계 platform I/O (crates/platform)
- 프로세스 그룹 실행·종료(Q2), HTTP 받기·sha256·리다이렉트, JSON 원자 쓰기·.bak, zip 해제, quarantine, 쓰기 검사, 시계.
- 완료: sh 손자 프로세스 그룹 종료 테스트, 원자 쓰기·손상 .bak 테스트(T7.2·T9.3 의 저장 부분), zip 경로 탈출 거부 테스트 PASS.

## 3단계 engine 흐름 (crates/engine)
- F1·F2 tool_manager · F4 queue_runner·download_job · F9 settings_service · F7 history_service · F12 update_check · F13 shutdown.
- 완료: 가짜 포트로 T1.1·T1.2·T1.4·T1.5·T2.1·T2.3·T4.*·T7.*·T9.2·T12.3·T13.2 PASS.

## 4단계 데스크톱·화면 (src-tauri, src)
- 명령·이벤트(ipc-and-platform.md 표), lifecycle(F13), 화면: 입력 F3 · 큐·진행·로그 F4·F6 · 기록 F7 · 알림 F8 · 설정 F9 · 다국어 F10 · 테마 F11 · 배너 F1·F2·F12.
- 완료: T6.3·T8.*·T10.*·T11.1·T13.1 vitest PASS, `cargo check -p ytd-desktop` 통과, Linux 에서 앱이 떠서 화면 id 가 prototype 과 일치.

## 5단계 Linux 실제 동작 점검
- Linux 개발용 도구 소스로 첫 실행 설치 → 포맷 7종 실제 다운로드 → 건너뛰기·중지·종료 후 프로세스 잔존 0 확인.
- 완료: 점검 결과를 docs/archive/ 에 기록, 발견 결함 수정.

## 6단계 릴리스 (레포 + .github)
- F14 release.yml(universal dmg, 서명 없음), README 첫 실행 안내. 사전 조건: 사용자가 gloriouslegacy/ytDownloaderMac 저장소 생성·원격 설정.
- 완료: 워크플로 최종 1회 성공(T14.1), Mac 수동 점검 목록(포맷 7종·알림·종료 정리) 사용자 확인.
