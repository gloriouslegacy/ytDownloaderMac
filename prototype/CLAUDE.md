# prototype/

버리는 GUI 목업. 제품 코드가 아니다.

- 화면 하나에 html 하나, 파일당 500줄 이하.
- `.md` 를 두지 않는다(설명은 html 안 주석).
- 외부 CDN·외부 폰트·외부 스크립트 금지. CSS·JS 는 html 안에 인라인.
- 제품 코드(src/, src-tauri/)는 이 폴더를 import 하지 않는다.
- 동작은 가짜 데이터·클릭 전환만. 실제 다운로드·파일 접근 없음.
- 라이트/다크는 `prefers-color-scheme` + 수동 토글로 둘 다 보이게.
- 서브에이전트는 이 안내 파일을 고치지 않는다.
- 요구사항: docs/requirements/mac-app.md
