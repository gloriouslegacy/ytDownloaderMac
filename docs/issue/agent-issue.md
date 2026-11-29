| 일자 | 에이전트·발주명 | 오류 | 원인 | 수정 내용 |
|---|---|---|---|---|
| 2026-11-30 | implementer·s0c | scripts/check-imports.mjs 쓰기 게이트 거부(nav_required) | 발주 전 scripts/ 안내 파일 미작성(구조안에 scripts 폴더 누락) | 메인이 scripts/CLAUDE.md Write 후 s0c_r2 로 check-imports 만 재발주 |
| 2026-11-30 | implementer·s3_tools | conflict: 통합 테스트에서 비공개 모듈 접근 불가·dead_code | 발주가 lib.rs 수정 금지인데 골격이 `mod` 비공개 선언 | 메인이 lib.rs 를 pub mod 로 수정, 실행 중 3건에 공지, s3_tools_r2 재발주 |
