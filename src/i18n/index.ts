// F10 다국어: t(key, params) · 현재 언어(ko 기본) · 누락 키는 ko 로 대체하고 onMissing 으로 알림(→ log_ui).
// 언어 변경은 onLanguageChange 구독자에게 즉시 알린다. 오류·사유 코드는 codeText 로 `<group>.<code>` 키를 찾는다.
import { ko, type Messages } from './ko';
import { en } from './en';

export type Language = 'ko' | 'en';
export type Params = Record<string, string | number | undefined>;
export type Catalogs = { ko: Messages; en: Partial<Messages> };
/** 코드 문구 그룹: 실패 사유(FailureReason)·큐 추가·기록·설정·도구 오류 코드. */
export type CodeGroup = 'reason' | 'queueError' | 'historyError' | 'settingsError' | 'toolError';

type Table = Partial<Record<string, string>>;

function interpolate(text: string, params?: Params): string {
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const value = params[name];
    return value === undefined ? whole : String(value);
  });
}

export function createI18n(catalogs: Catalogs) {
  let lang: Language = 'ko';
  const listeners = new Set<(lang: Language) => void>();
  let missing: (key: string, lang: Language) => void = () => {};

  /** 현재 언어 → ko 순으로 찾는다. 현재 언어에 없으면 onMissing, 어디에도 없으면 키 그대로. */
  function t(key: string, params?: Params): string {
    const own = (catalogs[lang] as Table)[key];
    if (own !== undefined) return interpolate(own, params);
    missing(key, lang);
    return interpolate((catalogs.ko as Table)[key] ?? key, params);
  }

  /** `{code, ...필드}` 를 `<group>.<code>` 문구로. 모르는 코드는 onMissing + "알 수 없는 오류 (code)". */
  function codeText(group: CodeGroup, payload: { code: string } & Params): string {
    const key = `${group}.${payload.code}`;
    if (key in catalogs.ko) return t(key, payload);
    missing(key, lang);
    return t('error.unknown', { code: payload.code });
  }

  function setLanguage(next: Language): void {
    if (next === lang) return;
    lang = next;
    listeners.forEach((listener) => listener(next));
  }

  /** 구독 해제 함수를 돌려준다. */
  function onLanguageChange(listener: (lang: Language) => void): () => void {
    listeners.add(listener);
    return () => listeners.delete(listener);
  }

  function onMissing(callback: (key: string, lang: Language) => void): void {
    missing = callback;
  }

  return { t, codeText, setLanguage, getLanguage: () => lang, onLanguageChange, onMissing };
}

export const { t, codeText, setLanguage, getLanguage, onLanguageChange, onMissing } = createI18n({ ko, en });

/** 도구 오류 `{code, detail}` — detail 은 `ffmpeg` 또는 Http 면 `ffmpeg:404`(engine ToolsError::to_dto). */
export function toolErrorText(error: { code: string; detail?: string }): string {
  return codeText('toolError', { ...error, status: error.detail?.split(':')[1] });
}
