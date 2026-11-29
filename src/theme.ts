// F11 테마: 설정값(system|light|dark) → 적용 테마. 목록 밖 값은 system(F9 키 단위 대체와 같은 규칙).
export type ThemeSetting = 'system' | 'light' | 'dark';
export type AppliedTheme = 'light' | 'dark';

const DARK_QUERY = '(prefers-color-scheme: dark)';

export function resolveTheme(setting: string, systemDark: boolean): AppliedTheme {
  if (setting === 'light' || setting === 'dark') return setting;
  return systemDark ? 'dark' : 'light';
}

// 루트 요소의 data-theme 을 설정하고 시스템 외관 변경을 실시간 반영한다.
// 설정이 바뀌면 반환된 해제 함수를 부른 뒤 새 값으로 다시 호출한다.
export function applyTheme(
  setting: string,
  root: HTMLElement = document.documentElement,
  media: MediaQueryList = window.matchMedia(DARK_QUERY),
): () => void {
  const apply = () => {
    root.dataset.theme = resolveTheme(setting, media.matches);
  };
  apply();
  media.addEventListener('change', apply);
  return () => media.removeEventListener('change', apply);
}
