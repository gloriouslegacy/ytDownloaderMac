import { describe, expect, it } from 'vitest';
import { createI18n } from '../../i18n';
import { en } from '../../i18n/en';
import { ko } from '../../i18n/ko';
import { checkResultText } from './about';
import { groupFormats, parseMaxN } from './defaults';
import { errorText, fieldError } from './general';
import { checkedText, queueBusy, updateDisabled, updateResultText } from './tools';

const { t } = createI18n({ ko, en });
const idle = { waiting: 0, running: 0, failed: 2 };

describe('parseMaxN (T9.4 — 범위 판정은 Rust)', () => {
  it('정수면 범위 밖이어도 그대로 넘긴다', () => {
    expect(parseMaxN(' 20 ')).toBe(20);
    expect(parseMaxN('0')).toBe(0);
    expect(parseMaxN('1000')).toBe(1000);
    expect(parseMaxN('-1')).toBe(-1);
  });
  it('정수가 아니면 null', () => {
    for (const raw of ['', ' ', '5.5', 'abc']) expect(parseMaxN(raw)).toBeNull();
  });
});

describe('설정 거부 문구', () => {
  it('거부된 키의 입력칸에만 문구', () => {
    const error = { key: 'maxN', code: 'OutOfRange' };
    expect(fieldError(t, error, 'maxN')).toBe('1~999 사이로 입력해 주세요');
    expect(fieldError(t, error, 'subtitles.lang')).toBe('');
    expect(fieldError(t, null, 'maxN')).toBe('');
    expect(fieldError(t, { key: 'saveDir', code: 'NotWritable' }, 'saveDir')).toBe('이 폴더에 쓸 수 없어요');
  });
  it('모르는 코드는 알 수 없는 오류', () => {
    expect(errorText(t, 'settingsError', 'Weird')).toBe('알 수 없는 오류 (Weird)');
  });
});

describe('groupFormats', () => {
  it('영상·음원으로 나누고 순서 유지', () => {
    const g = groupFormats([
      { id: 'best', kind: 'video' },
      { id: 'mp3', kind: 'audio' },
      { id: 'p720', kind: 'video' },
    ]);
    expect(g.video.map((f) => f.id)).toEqual(['best', 'p720']);
    expect(g.audio.map((f) => f.id)).toEqual(['mp3']);
  });
});

describe('도구 업데이트 버튼(F2)', () => {
  it('진행·대기 항목이 있으면 비활성', () => {
    expect(queueBusy(idle)).toBe(false);
    expect(queueBusy({ ...idle, waiting: 1 })).toBe(true);
    expect(updateDisabled({ ...idle, running: 1 }, 'ready', false)).toBe(true);
  });
  it('설치·업데이트 중이거나 요청 대기 중이면 비활성', () => {
    expect(updateDisabled(idle, 'ready', false)).toBe(false);
    expect(updateDisabled(idle, 'missing', false)).toBe(false);
    expect(updateDisabled(idle, 'updating', false)).toBe(true);
    expect(updateDisabled(idle, 'installing', false)).toBe(true);
    expect(updateDisabled(idle, 'ready', true)).toBe(true);
  });
});

describe('도구 탭 문구', () => {
  const fmt = (ms: number) => `T${ms}`;
  it('마지막 확인 줄', () => {
    expect(checkedText(t, null, 100_000, fmt)).toBe('');
    expect(checkedText(t, 50_000, 100_000, fmt)).toBe('방금 확인');
    expect(checkedText(t, 1, 100_000, fmt)).toBe('마지막 확인: T1 · 하루 1회 자동 확인');
  });
  it('수동 업데이트 결과', () => {
    expect(updateResultText(t, null)).toBe('');
    expect(updateResultText(t, { result: 'latest' })).toBe('최신 버전이에요');
    expect(updateResultText(t, { result: 'updated' })).toBe('');
    expect(updateResultText(t, { error: { code: 'Http', detail: 'ffmpeg:404' } })).toBe(
      '업데이트하지 못했어요: 서버 응답 오류 (HTTP 404)',
    );
    expect(updateResultText(t, { error: { code: 'QueueBusy' } })).toBe(
      '업데이트하지 못했어요: 다운로드 중엔 업데이트할 수 없어요',
    );
  });
});

describe('업데이트 확인 결과(F12)', () => {
  it('결과별 문구', () => {
    const update = { version: 'v1.2.0', url: 'https://example.invalid' };
    expect(checkResultText(t, 'newer', update)).toContain('v1.2.0');
    expect(checkResultText(t, 'latest', null)).toBe('최신 버전이에요');
    expect(checkResultText(t, 'failed', null)).toBe('업데이트를 확인하지 못했어요');
    expect(checkResultText(t, null, null)).toBe('');
  });
});
