import { describe, expect, it, vi } from 'vitest';
import { createNotifier, notifyMessage, type NotifyEvent } from './notify';

const ok: NotifyEvent = { kind: 'item:finished', payload: { id: '1', title: 'A', ok: true } };
const failed: NotifyEvent = {
  kind: 'item:finished',
  payload: { id: '2', title: 'B', ok: false, reason: 'network' },
};
const drained: NotifyEvent = { kind: 'queue:drained', payload: { done: 2, failed: 1 } };

describe('T8.1 notifyMessage', () => {
  it('항목 완료 → notify.done + 제목', () => {
    expect(notifyMessage(ok)).toEqual({ key: 'notify.done', params: { title: 'A' } });
  });
  it('항목 실패 → notify.failed + 제목', () => {
    expect(notifyMessage(failed)).toEqual({ key: 'notify.failed', params: { title: 'B' } });
  });
  it('큐 종료 → notify.drained + 완료·실패 수', () => {
    expect(notifyMessage(drained)).toEqual({ key: 'notify.drained', params: { done: 2, failed: 1 } });
  });
  it('켬이면 번역된 문구로 send', () => {
    const send = vi.fn();
    const t = (key: string, params?: Record<string, string | number>) => `${key}:${JSON.stringify(params)}`;
    createNotifier({ send, t, enabled: () => true })(ok);
    expect(send).toHaveBeenCalledWith('notify.done:{"title":"A"}');
  });
});

describe('T8.2 알림 끔', () => {
  it('끔이면 어떤 이벤트에도 send 미호출', () => {
    const send = vi.fn();
    const notify = createNotifier({ send, t: (k) => k, enabled: () => false });
    for (const e of [ok, failed, drained]) expect(notify(e)).toBeUndefined();
    expect(send).not.toHaveBeenCalled();
  });
});
