import { describe, expect, it, vi } from 'vitest';
import { createI18n, toolErrorText } from './index';
import { ko } from './ko';
import { en } from './en';

describe('T10.1 ko/en 키 집합', () => {
  it('ko 와 en 의 키 집합이 같다', () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(ko).sort());
  });

  it('자리표시자 이름이 언어마다 같다', () => {
    const names = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort();
    for (const key of Object.keys(ko) as (keyof typeof ko)[]) {
      expect(names(en[key]), key).toEqual(names(ko[key]));
    }
  });
});

describe('T10.2 누락 키 ko 대체', () => {
  const { 'input.enqueue': _dropped, ...partialEn } = en;

  it('en 에 없는 키는 ko 문구로 표시하고 onMissing 에 키 이름을 넘긴다', () => {
    const i18n = createI18n({ ko, en: partialEn });
    const onMissing = vi.fn();
    i18n.onMissing(onMissing);
    i18n.setLanguage('en');
    expect(i18n.t('input.enqueue')).toBe('큐에 추가');
    expect(onMissing).toHaveBeenCalledWith('input.enqueue', 'en');
    expect(i18n.t('queue.stopAll')).toBe('Stop All');
    expect(onMissing).toHaveBeenCalledTimes(1);
  });

  it('모르는 코드는 onMissing 후 알 수 없는 오류 문구', () => {
    const i18n = createI18n({ ko, en });
    const onMissing = vi.fn();
    i18n.onMissing(onMissing);
    expect(i18n.codeText('reason', { code: 'Nope' })).toBe('알 수 없는 오류 (Nope)');
    expect(onMissing).toHaveBeenCalledWith('reason.Nope', 'ko');
  });
});

describe('언어 전환·문구 조립', () => {
  it('기본 ko, 바꾸면 구독자에 즉시 알리고 문구가 바뀐다(F10 예시)', () => {
    const i18n = createI18n({ ko, en });
    const listener = vi.fn();
    const off = i18n.onLanguageChange(listener);
    expect(i18n.t('input.enqueue')).toBe('큐에 추가');
    i18n.setLanguage('en');
    expect(listener).toHaveBeenCalledWith('en');
    expect(i18n.t('input.enqueue')).toBe('Add to Queue');
    off();
    i18n.setLanguage('ko');
    expect(listener).toHaveBeenCalledTimes(1);
  });

  it('실패 사유 코드(F4)', () => {
    const { codeText } = createI18n({ ko, en });
    expect(codeText('reason', { code: 'Unavailable', raw: 'Video unavailable' })).toBe(
      '영상을 볼 수 없음: Video unavailable',
    );
    expect(codeText('reason', { code: 'Partial', failed: 2, total: 5 })).toBe('5개 중 2개 실패');
    expect(codeText('reason', { code: 'Raw', text: 'boom' })).toBe('boom');
  });

  it('도구 오류 코드 — Http 는 detail 의 상태 코드를 쓴다(F1)', () => {
    expect(toolErrorText({ code: 'Network', detail: 'ffmpeg' })).toBe('네트워크 연결 실패');
    expect(toolErrorText({ code: 'Http', detail: 'ffmpeg:404' })).toBe('서버 응답 오류 (HTTP 404)');
  });

  it('알림 문구 키(F8, notify.ts)', () => {
    const { t } = createI18n({ ko, en });
    expect(t('notify.drained', { done: 2, failed: 0 })).toBe('모든 다운로드가 끝났어요 (완료 2 · 실패 0)');
  });
});
