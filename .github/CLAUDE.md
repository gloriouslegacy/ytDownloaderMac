# .github/
역할: 릴리스 빌드 워크플로(F14)가 바뀔 때 수정된다
공개 진입점: workflows/release.yml — `v*` 태그 푸시 또는 수동 실행(workflow_dispatch)
의존: 들어오는 것 없음 · 나가는 것 레포 전체 빌드(npm·cargo·tauri CLI·gh) · 금지: 서명·공증 단계(C4), 평소 push·PR 마다 도는 CI(C5 — 최종 1회만), 서드파티 액션
| 파일 | 역할 |
|---|---|
| workflows/release.yml | macos-15 러너: 타깃 추가 → 태그·버전 확인 → npm ci → tauri build --target universal-apple-darwin → dmg 확인 → gh release create(릴리스 노트에 첫 실행 안내) |
규칙: 태그는 반드시 `v` + src-tauri/tauri.conf.json 의 version(다르면 실패). 수동 실행은 그 태그로 새 Release(이미 있으면 실패). 공식 액션(checkout·setup-node)은 주 버전 태그 고정. 비밀 값은 GITHUB_TOKEN 만. 첫 실행 안내 문구는 README 와 이 파일 두 곳 — 같이 고친다. 실행 전 사용자 확인(최종 1회).
ADR: docs/design/ipc-and-platform.md(C5), docs/spec/mac-app.md F14
