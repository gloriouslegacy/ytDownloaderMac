import { describe, expect, it } from 'vitest';
import { formatEta, formatFinishedAt, formatSpeed, playlistPosition, progressText } from './format';

describe('F6 속도 표기', () => {
  it.each([
    ['3.10MiB/s', '3.1MB/s'],
    ['512.00KiB/s', '512.0KB/s'],
    ['1.25GiB/s', '1.3GB/s'],
    ['800.00B/s', '800.0B/s'],
    ['Unknown B/s', 'Unknown B/s'],
  ])('%s → %s', (raw, shown) => {
    expect(formatSpeed(raw)).toBe(shown);
  });
});

describe('F6 남은 시간 표기', () => {
  it.each([
    [37, '0:37'],
    [59 * 60 + 59, '59:59'],
    [3600, '1:00:00'],
    [3 * 3600 + 5 * 60 + 9, '3:05:09'],
  ])('%d초 → %s', (sec, shown) => {
    expect(formatEta(sec)).toBe(shown);
  });

  it('Unknown(없음) → undefined', () => {
    expect(formatEta(undefined)).toBeUndefined();
  });
});

describe('F6 진행 문자열', () => {
  it('명세 예시 42% · 3.1MB/s · 남은 0:37', () => {
    expect(progressText({ percent: 42.0, speed: '3.10MiB/s', eta: 37 })).toBe('42% · 3.1MB/s · 남은 0:37');
  });

  it('ETA 가 Unknown 이면 남은 시간 부분 생략', () => {
    expect(progressText({ percent: 99.9, speed: '3.10MiB/s' })).toBe('99% · 3.1MB/s');
  });

  it('재생목록 위치 2/5', () => {
    expect(playlistPosition(2, 5)).toBe('2/5');
    expect(playlistPosition(2, undefined)).toBeUndefined();
  });
});

describe('F7 완료 시각', () => {
  it('로컬 시각의 시·분을 포함한다', () => {
    const at = new Date(2026, 10, 30, 23, 41).getTime();
    expect(formatFinishedAt(at)).toMatch(/41/);
  });
});
