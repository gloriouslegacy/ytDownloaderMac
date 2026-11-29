import { describe, expect, it } from 'vitest';
import { LogBuffer, MAX_LOG_LINES } from './logbuf';

describe('T6.3 로그 5,000줄 상한', () => {
  it('5,000줄까지는 그대로 유지한다', () => {
    const buf = new LogBuffer();
    buf.push(Array.from({ length: MAX_LOG_LINES }, (_, i) => `line ${i}`));
    expect(buf.size).toBe(5000);
    expect(buf.text().split('\n')[0]).toBe('line 0');
  });

  it('초과하면 앞부분을 지우고 최근 5,000줄만 남긴다', () => {
    const buf = new LogBuffer();
    buf.push(Array.from({ length: 4990 }, (_, i) => `line ${i}`));
    buf.push(Array.from({ length: 20 }, (_, i) => `line ${4990 + i}`));
    const lines = buf.text().split('\n');
    expect(buf.size).toBe(5000);
    expect(lines.length).toBe(5000);
    expect(lines[0]).toBe('line 10');
    expect(lines[4999]).toBe('line 5009');
  });
});
