import { describe, expect, it } from 'vitest';
import { initState, reduce, type Action } from './store';
import type { Bootstrap, QueueItem, QueueSnapshot } from './types';

function boot(): Bootstrap {
  return {
    settings: {
      saveDir: '/Users/u/Downloads',
      defaultFormat: 'best',
      subtitles: { enabled: false, lang: 'ko', format: 'srt' },
      thumbnail: false,
      structured: false,
      maxN: 5,
      singleOnly: false,
      language: 'ko',
      theme: 'system',
      notify: true,
      ytdlpCheckedAt: null,
    },
    formats: [{ id: 'best', kind: 'video' }],
    tools: { phase: 'missing', progress: {}, versions: {} },
    queue: { items: [], paused: false, summary: { waiting: 0, running: 0, failed: 0 } },
    history: [
      { id: 'h2', title: 'B', url: 'https://b', format: 'mp3', finishedAt: 2, ok: true, path: '/d/B.mp3' },
      { id: 'h1', title: 'A', url: 'https://a', format: 'best', finishedAt: 1, ok: false, path: '/d' },
    ],
    appVersion: '1.0.0',
    binDir: '/app/bin',
  };
}

function snap(...items: QueueItem[]): QueueSnapshot {
  return { items, paused: false, summary: { waiting: 0, running: 0, failed: 0 } };
}
const item = (id: number, s: Partial<QueueItem> = {}): QueueItem =>
  ({ id, url: `https://y/${id}`, title: `https://y/${id}`, format: 'best', state: 'waiting', ...s }) as QueueItem;

describe('store reduce', () => {
  it('tools:state 는 도구 상태를 교체한다', () => {
    const s = reduce(initState(boot()), {
      kind: 'toolsState',
      payload: { phase: 'installing', progress: { ytdlp: 100, ffmpeg: 63 }, versions: {} },
    });
    expect(s.tools.phase).toBe('installing');
    expect(s.tools.progress.ffmpeg).toBe(63);
  });

  it('queue:progress 는 항목별로 쌓고 queue:changed 는 진행 중이 아닌 항목의 진행을 버린다', () => {
    let s = reduce(initState(boot()), { kind: 'queueChanged', payload: snap(item(1, { state: 'running' }), item(2)) });
    s = reduce(s, { kind: 'queueProgress', payload: { id: 1, percent: 42, speed: '3.10MiB/s', eta: 37, stage: 'downloading' } });
    expect(s.progress[1]?.percent).toBe(42);

    s = reduce(s, { kind: 'queueChanged', payload: snap(item(1, { state: 'done', alreadyExists: false }), item(2, { state: 'running' })) });
    expect(s.progress[1]).toBeUndefined();
    expect(s.queue.items[1].state).toBe('running');
  });

  it('settings:changed 와 settingsSaved 는 설정을 교체하고 저장 거부 표시를 지운다', () => {
    let s = reduce(initState(boot()), {
      kind: 'commandFailed',
      command: 'settingsUpdate',
      error: { code: 'OutOfRange', detail: 'maxN' },
    });
    expect(s.settingsError).toEqual({ key: 'maxN', code: 'OutOfRange' });
    expect(s.settings.maxN).toBe(5);

    s = reduce(s, { kind: 'settingsSaved', settings: { ...s.settings, maxN: 20 } });
    expect(s.settings.maxN).toBe(20);
    expect(s.settingsError).toBeNull();

    s = reduce(s, { kind: 'settingsChanged', payload: { ...s.settings, theme: 'dark' } });
    expect(s.settings.theme).toBe('dark');
  });

  it('폴더 배너는 settingsSaved·settings:changed 때도 지운다', () => {
    const failed: Action = { kind: 'commandFailed', command: 'queueAdd', error: { code: 'NotWritable', detail: '/x' } };
    let s = reduce(initState(boot()), failed);
    s = reduce(s, { kind: 'settingsSaved', settings: { ...s.settings, saveDir: '/ok' } });
    expect(s.banners.folder).toBeNull();
    s = reduce(reduce(s, failed), { kind: 'settingsChanged', payload: { ...s.settings, saveDir: '/ok2' } });
    expect(s.banners.folder).toBeNull();
  });

  it('bootstrap 의 binDir 를 상태에 싣는다', () => {
    expect(initState(boot()).binDir).toBe('/app/bin');
  });

  it('저장 실패(SaveFailed)는 설정·기록 토스트로 간다', () => {
    let s = reduce(initState(boot()), { kind: 'commandFailed', command: 'settingsUpdate', error: { code: 'SaveFailed' } });
    expect(s.toast).toBe('settingsSaveFailed');
    s = reduce(s, { kind: 'toastDismissed' });
    s = reduce(s, { kind: 'commandFailed', command: 'historyClear', error: { code: 'SaveFailed' } });
    expect(s.toast).toBe('historySaveFailed');
  });

  it('메인 창 설정 거부 토스트(toastError)는 문구 코드를 싣고 닫으면 지운다, 입력칸 문구는 건드리지 않는다', () => {
    const error = { code: 'OutOfRange', detail: 'maxN' };
    let s = reduce(initState(boot()), { kind: 'toastError', group: 'settingsError', error });
    expect(s.toastError).toEqual({ group: 'settingsError', error });
    expect(s.settingsError).toBeNull();
    s = reduce(s, { kind: 'toastDismissed' });
    expect(s.toastError).toBeNull();
  });

  it('queue_add NotWritable 은 폴더 배너, 다음 성공은 배너를 지우고 경고 개수를 남긴다', () => {
    let s = reduce(initState(boot()), {
      kind: 'commandFailed',
      command: 'queueAdd',
      error: { code: 'NotWritable', detail: '/Volumes/x' },
    });
    expect(s.banners.folder).toBe('/Volumes/x');

    s = reduce(s, {
      kind: 'enqueued',
      result: { added: [1], remainingText: 'hello', invalidCount: 1, duplicateCount: 0, unprocessedCount: 0 },
    });
    expect(s.banners.folder).toBeNull();
    expect(s.urlWarning).toEqual({ invalid: 1, duplicate: 0, unprocessed: 0 });

    s = reduce(s, {
      kind: 'enqueued',
      result: { added: [2], remainingText: '', invalidCount: 0, duplicateCount: 0, unprocessedCount: 0 },
    });
    expect(s.urlWarning).toBeNull();
  });

  it('기록: reveal NotFound 는 없음 표시, 삭제·전체 삭제는 명령 성공 뒤에만 반영', () => {
    let s = reduce(initState(boot()), { kind: 'commandFailed', command: 'historyReveal', error: { code: 'NotFound' }, target: 'h1' });
    expect(s.missingHistory).toEqual(['h1']);
    s = reduce(s, { kind: 'historyRemoved', id: 'h2' });
    expect(s.history.map((h) => h.id)).toEqual(['h1']);
    s = reduce(s, { kind: 'historyCleared' });
    expect(s.history).toEqual([]);
    expect(s.missingHistory).toEqual([]);
  });

  it('history:changed 는 기록 목록을 교체하고 없어진 id 의 없음 표시를 지우며, saveFailed 면 기록 토스트', () => {
    const [h2, h1] = boot().history;
    let s = reduce(initState(boot()), { kind: 'commandFailed', command: 'historyReveal', error: { code: 'NotFound' }, target: 'h1' });
    s = reduce(s, { kind: 'historyChanged', payload: { entries: [h1], saveFailed: false } });
    expect(s.history).toEqual([h1]);
    expect(s.missingHistory).toEqual(['h1']);
    expect(s.toast).toBeNull();

    s = reduce(s, { kind: 'historyChanged', payload: { entries: [h2], saveFailed: true } });
    expect(s.history).toEqual([h2]);
    expect(s.missingHistory).toEqual([]);
    expect(s.toast).toBe('historySaveFailed');
  });

  it('app:update·수동 확인 newer 는 업데이트 배너, Network 실패는 failed', () => {
    let s = reduce(initState(boot()), { kind: 'appUpdate', payload: { version: '1.2.0', url: 'https://r' } });
    expect(s.banners.update).toEqual({ version: '1.2.0', url: 'https://r' });
    s = reduce(s, { kind: 'commandFailed', command: 'appCheckUpdate', error: { code: 'Network' } });
    expect(s.updateCheck).toBe('failed');
    s = reduce(s, { kind: 'updateChecked', result: { result: 'latest' } });
    expect(s.updateCheck).toBe('latest');
    expect(s.banners.update?.version).toBe('1.2.0');
  });

  it('알림·로그 이벤트는 화면 상태를 바꾸지 않고, 모르는 명령 실패는 lastError 에 남는다', () => {
    const s0 = initState(boot());
    expect(reduce(s0, { kind: 'itemFinished', payload: { id: 1, title: 'A', ok: true } })).toBe(s0);
    expect(reduce(s0, { kind: 'queueDrained', payload: { done: 1, failed: 0 } })).toBe(s0);
    expect(reduce(s0, { kind: 'logLines', payload: { id: 1, lines: ['x'] } })).toBe(s0);
    const s = reduce(s0, { kind: 'commandFailed', command: 'queueAdd', error: { code: 'ToolsNotReady' } });
    expect(s.lastError).toEqual({ command: 'queueAdd', error: { code: 'ToolsNotReady' } });
  });

  it('app:close-requested 는 모달을 열고 closeDismissed 가 닫는다', () => {
    let s = reduce(initState(boot()), { kind: 'closeRequested', payload: { running: true } });
    expect(s.closeRequested).toBe(true);
    s = reduce(s, { kind: 'closeDismissed' });
    expect(s.closeRequested).toBe(false);
  });
});
