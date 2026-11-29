// F6 로그 패널 버퍼: 최근 5,000줄만 유지(초과 시 앞부분 삭제), 전체 텍스트는 [복사]용.
export const MAX_LOG_LINES = 5000;

export class LogBuffer {
  private lines: string[] = [];

  constructor(private readonly max = MAX_LOG_LINES) {}

  push(lines: readonly string[]): void {
    this.lines = this.lines.concat(lines).slice(-this.max);
  }

  get size(): number {
    return this.lines.length;
  }

  text(): string {
    return this.lines.join('\n');
  }
}
