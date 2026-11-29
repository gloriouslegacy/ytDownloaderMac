import { describe, expect, it } from 'vitest';
import { t } from '../i18n';
import type { QueueItem, QueueSnapshot } from '../types';
import { canClearDone, rowActions, rowDetail, summaryText } from './queue';

const base = { id: 1, url: 'https://youtu.be/abc', title: 'Lo-fi Mix', format: 'p1080' } as const;
const running: QueueItem = { ...base, state: 'running' };
const waiting: QueueItem = { ...base, state: 'waiting' };
const done: QueueItem = { ...base, state: 'done', alreadyExists: false };
const skipped: QueueItem = { ...base, state: 'skipped' };
const failed: QueueItem = { ...base, state: 'failed', reason: { code: 'Unavailable', raw: 'Video unavailable' } };

describe('F4 상태별 행 버튼', () => {
  it.each<[string, QueueItem, string[]]>([
    ['running', running, ['skip']],
    ['failed', failed, ['retry']],
    ['skipped', skipped, ['retry']],
    ['waiting', waiting, ['delete']],
    ['done', done, []],
  ])('%s', (_state, item, actions) => {
    expect(rowActions(item)).toEqual(actions);
  });
});

describe('F4·F6 행 상세 한 줄', () => {
  it('진행: 단계 · n/m · 수치', () => {
    const p = { id: 1, percent: 42, speed: '3.10MiB/s', eta: 37, index: 2, count: 5, stage: 'downloading' } as const;
    expect(rowDetail(running, p, t)).toBe('다운로드 중 · 2/5 · 42% · 3.1MB/s · 남은 0:37');
  });

  it('진행 줄이 없으면 비운다(바는 불확정)', () => {
    expect(rowDetail(running, undefined, t)).toBe('');
  });

  it('단계만 있으면 단계만', () => {
    expect(rowDetail(running, { id: 1, stage: 'converting' }, t)).toBe('변환 중');
  });

  it('실패: 사유 코드 문구', () => {
    expect(rowDetail(failed, undefined, t)).toBe('영상을 볼 수 없음: Video unavailable');
    const partial: QueueItem = { ...base, state: 'failed', reason: { code: 'Partial', failed: 2, total: 5 } };
    expect(rowDetail(partial, undefined, t)).toBe('5개 중 2개 실패');
  });

  it('완료: 이미 있음일 때만 표시', () => {
    expect(rowDetail({ ...base, state: 'done', alreadyExists: true }, undefined, t)).toBe('이미 있음');
    expect(rowDetail(done, undefined, t)).toBe('');
  });

  it('대기: 제목 자리가 URL 이면 안내', () => {
    expect(rowDetail({ ...waiting, title: base.url }, undefined, t)).toBe('제목 정보를 받기 전');
    expect(rowDetail(waiting, undefined, t)).toBe('');
  });
});

describe('F4 툴바', () => {
  const snapshot = (items: QueueItem[], paused: boolean): QueueSnapshot => ({
    items,
    paused,
    summary: { waiting: 3, running: 1, failed: 1 },
  });

  it('요약, 중지 상태면 앞에 중지됨', () => {
    expect(summaryText(snapshot([], false), t)).toBe('3개 대기 · 1개 진행 · 1개 실패');
    expect(summaryText(snapshot([], true), t)).toBe('중지됨 · 3개 대기 · 1개 진행 · 1개 실패');
  });

  it('완료 항목이 있을 때만 [완료 항목 지우기]', () => {
    expect(canClearDone(snapshot([waiting, failed, skipped], false))).toBe(false);
    expect(canClearDone(snapshot([waiting, done], false))).toBe(true);
  });
});
