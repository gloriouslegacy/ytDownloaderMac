import { describe, expect, it } from 'vitest';
import { ko } from '../i18n/ko';
import type { ToastKind } from '../store';
import { t } from '../i18n';
import { TOAST_MS, toastKey, toastText } from './toast';

describe('F7·F9 toast', () => {
  it('토스트 종류마다 문구 키가 카탈로그에 있다', () => {
    const kinds: ToastKind[] = ['historySaveFailed', 'settingsSaveFailed'];
    for (const kind of kinds) expect(ko).toHaveProperty([toastKey(kind)]);
  });
  it('문구: toast 키 · toastError 는 코드 문구 · 둘 다 있으면 toastError · 없으면 null', () => {
    const error = { group: 'settingsError' as const, error: { code: 'NotWritable' } };
    expect(toastText({ toast: 'historySaveFailed', toastError: null }, t)).toBe(ko['toast.historySaveFailed']);
    expect(toastText({ toast: null, toastError: error }, t)).toBe(ko['settingsError.NotWritable']);
    expect(toastText({ toast: 'settingsSaveFailed', toastError: error }, t)).toBe(ko['settingsError.NotWritable']);
    expect(toastText({ toast: null, toastError: null }, t)).toBeNull();
  });
  it('4초 표시', () => {
    expect(TOAST_MS).toBe(4000);
  });
});
