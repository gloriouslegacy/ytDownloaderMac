import { describe, expect, it } from 'vitest';
import type { FormatInfo, ToolsPhase } from '../types';
import { appendLines, canEnqueue, dropText, isAudioFormat, warningMessages } from './input';

describe('F3 붙여넣기·드롭은 입력창 끝에 줄 단위로 덧붙인다', () => {
  it.each([
    ['', 'https://a', 'https://a'],
    ['https://a', 'https://b', 'https://a\nhttps://b'],
    ['https://a\n', 'https://b', 'https://a\nhttps://b'],
    ['https://a', '  \n', 'https://a'],
  ])('%j + %j → %j', (current, incoming, expected) => {
    expect(appendLines(current, incoming)).toBe(expected);
  });
});

describe('F3 드롭 데이터', () => {
  const data = (map: Record<string, string>) => (type: string) => map[type] ?? '';

  it('text/uri-list 를 우선하고 # 주석 줄은 뺀다', () => {
    const get = data({ 'text/uri-list': '# comment\r\nhttps://a\r\nhttps://b\r\n', 'text/plain': 'x' });
    expect(dropText(get)).toBe('https://a\nhttps://b');
  });

  it('uri-list 가 없으면 text/plain', () => {
    expect(dropText(data({ 'text/plain': 'https://c\nhello' }))).toBe('https://c\nhello');
  });
});

describe('F3 [큐에 추가] 활성', () => {
  it('도구 준비 완료 + 빈 입력 아님이면 켠다', () => {
    expect(canEnqueue('https://a', 'ready', false)).toBe(true);
  });

  it.each<ToolsPhase>(['missing', 'installing', 'updating', 'failed'])('도구 %s 면 끈다', (phase) => {
    expect(canEnqueue('https://a', phase, false)).toBe(false);
  });

  it('빈 입력(공백·빈 줄만)이면 끈다', () => {
    expect(canEnqueue(' \n\t\n', 'ready', false)).toBe(false);
  });

  it('추가 요청 중이면 끈다', () => {
    expect(canEnqueue('https://a', 'ready', true)).toBe(false);
  });
});

describe('F3 음원 포맷 판정(자막 옵션 비활성, T3.4)', () => {
  const formats: FormatInfo[] = [
    { id: 'best', kind: 'video' },
    { id: 'mp3', kind: 'audio' },
  ];

  it.each([
    ['mp3', true],
    ['best', false],
    ['unknown', false],
  ])('%s → %s', (format, audio) => {
    expect(isAudioFormat(formats, format)).toBe(audio);
  });
});

describe('F3 경고 문구 키·개수', () => {
  it('경고가 없으면 빈 목록', () => {
    expect(warningMessages(null)).toEqual([]);
  });

  it('0 이 아닌 것만 URL 아님·중복·미처리 순서로', () => {
    expect(warningMessages({ invalid: 1, duplicate: 0, unprocessed: 3 })).toEqual([
      { key: 'warn.invalid', count: 1 },
      { key: 'warn.tooMany', count: 3 },
    ]);
    expect(warningMessages({ invalid: 0, duplicate: 2, unprocessed: 0 })).toEqual([{ key: 'warn.duplicate', count: 2 }]);
  });
});
