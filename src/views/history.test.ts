import { describe, expect, it } from 'vitest';
import { ko } from '../i18n/ko';
import type { HistoryEntry } from '../types';
import { historyRow } from './history';

const entry = (over: Partial<HistoryEntry>): HistoryEntry => ({
  id: 'a',
  title: 'T',
  url: 'https://youtu.be/a',
  format: 'mp3',
  finishedAt: 0,
  ok: true,
  path: '/Users/me/Downloads/T.mp3',
  ...over,
});

describe('F7 historyRow', () => {
  it('성공 기록 → 성공 표시·[파인더에서 보기] 켬', () => {
    expect(historyRow(entry({}), [])).toEqual({
      missing: false,
      canReveal: true,
      statusKey: 'history.ok',
      badgeKey: 'badge.mp3',
    });
  });
  it('실패 기록 → 실패 표시·[파인더에서 보기] 끔', () => {
    const row = historyRow(entry({ ok: false }), []);
    expect(row.statusKey).toBe('history.failed');
    expect(row.canReveal).toBe(false);
  });
  it('NotFound 였던 기록 → "파일을 찾을 수 없음"·[파인더에서 보기] 끔', () => {
    const row = historyRow(entry({ id: 'b' }), ['b']);
    expect(row.missing).toBe(true);
    expect(row.canReveal).toBe(false);
  });
  it('모든 포맷의 배지 키가 문구 카탈로그에 있다', () => {
    const formats: HistoryEntry['format'][] = ['best', 'p1080', 'p720', 'p480', 'mp3', 'audioOriginal', 'flac'];
    for (const format of formats) expect(ko).toHaveProperty([historyRow(entry({ format }), []).badgeKey]);
  });
});
