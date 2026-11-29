# scripts/
역할: 개발·검사용 보조 스크립트(제품 코드 아님). 검사 규칙(D10)이 바뀔 때 수정된다
공개 진입점: package.json 의 npm 스크립트에서만 호출(예: check:imports → check-imports.mjs)
의존: 들어오는 것 package.json · 나가는 것 node 표준 모듈만 · 금지: npm 의존 추가, 제품 코드(src·crates)에서 import, 파일 쓰기(읽기·검사만)
| 파일 | 역할 |
|---|---|
| check-imports.mjs | src/ 의 `@tauri-apps/*` import 가 src/ipc.ts·src/native.ts 밖에 있으면 파일:줄 출력 후 exit 1 |
테스트: npm run check:imports (금지 import 를 임시로 넣어 실패 확인 후 제거)
규칙: 파일 350줄 이하. 실패 시 원인 위치를 한 줄씩 출력하고 0이 아닌 종료 코드.
ADR: docs/design/baseline.md (D10)
