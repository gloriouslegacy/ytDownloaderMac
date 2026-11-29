import { describe, expect, it } from 'vitest';
import type { ToolsState } from '../types';
import { nextSetupMode, toolRows } from './banners';

const tools = (over: Partial<ToolsState>): ToolsState => ({ phase: 'installing', progress: {}, versions: {}, ...over });

describe('F1 nextSetupMode', () => {
  it('설치 중·도구 없음 → 진행 배너', () => {
    expect(nextSetupMode('hidden', 'missing')).toBe('progress');
    expect(nextSetupMode('hidden', 'installing')).toBe('progress');
  });
  it('설치 실패 → 실패 배너(재시도)', () => {
    expect(nextSetupMode('progress', 'failed')).toBe('failed');
  });
  it('배너가 떠 있다가 ready → "준비 완료", 그대로 ready 가 또 와도 유지', () => {
    expect(nextSetupMode('progress', 'ready')).toBe('ready');
    expect(nextSetupMode('failed', 'ready')).toBe('ready');
    expect(nextSetupMode('ready', 'ready')).toBe('ready');
  });
  it('시작부터 ready·자동 업데이트(updating)는 배너 없음', () => {
    expect(nextSetupMode('hidden', 'ready')).toBe('hidden');
    expect(nextSetupMode('hidden', 'updating')).toBe('hidden');
  });
  it('실패 배너에서 도구 탭 [업데이트](updating) → 진행 배너', () => {
    expect(nextSetupMode('failed', 'updating')).toBe('progress');
  });
});

describe('F1 toolRows', () => {
  it('진행률·완료·대기 — ffmpeg 행은 ffmpeg·ffprobe 평균', () => {
    const rows = toolRows(tools({ progress: { ytdlp: 100, ffmpeg: 80, ffprobe: 40 } }));
    expect(rows).toEqual([
      { label: 'yt-dlp', percent: 100, status: 'done' },
      { label: 'ffmpeg · ffprobe', percent: 60, status: 'progress' },
      { label: 'deno', percent: 0, status: 'waiting' },
    ]);
  });
  it('진행 값이 없어도 버전이 있으면(이미 설치) 완료', () => {
    expect(toolRows(tools({ versions: { deno: '2.1.0' } }))[2].status).toBe('done');
  });
  it('실패 시 error.detail 의 도구 행만 실패(Http 는 `tool:status`)', () => {
    const rows = toolRows(tools({ phase: 'failed', progress: { ytdlp: 100, ffmpeg: 31 }, error: { code: 'Http', detail: 'ffmpeg:404' } }));
    expect(rows.map((r) => r.status)).toEqual(['done', 'failed', 'waiting']);
  });
  it('ffprobe 실패도 ffmpeg · ffprobe 행', () => {
    const rows = toolRows(tools({ phase: 'failed', error: { code: 'Network', detail: 'ffprobe' } }));
    expect(rows[1].status).toBe('failed');
  });
});
