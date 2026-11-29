// F8 완료 알림: item:finished·queue:drained 이벤트 → 알림 문구(i18n 키+파라미터) 결정과 끔 처리.
// 큐 종료 알림 생략(완료·실패 0)은 Rust 가 판정한다 — 여기서는 받은 이벤트대로 보낸다.
// 의존(알림 발송·번역·설정)은 주입받는다(@tauri-apps/* 는 native.ts 만).

// docs/design/ipc-and-platform.md 페이로드
export type ItemFinished = { id: string; title: string; ok: boolean; reason?: string };
export type QueueDrained = { done: number; failed: number };
export type NotifyEvent =
  | { kind: 'item:finished'; payload: ItemFinished }
  | { kind: 'queue:drained'; payload: QueueDrained };

export type NotifyParams = Record<string, string | number>;
export type NotifyMessage = { key: string; params: NotifyParams };

export function notifyMessage(event: NotifyEvent): NotifyMessage {
  if (event.kind === 'queue:drained') {
    const { done, failed } = event.payload;
    return { key: 'notify.drained', params: { done, failed } };
  }
  const { ok, title } = event.payload;
  return { key: ok ? 'notify.done' : 'notify.failed', params: { title } };
}

export type NotifierDeps<R> = {
  send: (text: string) => R;
  t: (key: string, params?: NotifyParams) => string;
  enabled: () => boolean;
};

// 알림 끔이면 send 를 부르지 않고 undefined. 발송 실패 처리는 send(native.ts) 쪽 책임.
export function createNotifier<R>({ send, t, enabled }: NotifierDeps<R>) {
  return (event: NotifyEvent): R | undefined => {
    if (!enabled()) return undefined;
    const { key, params } = notifyMessage(event);
    return send(t(key, params));
  };
}
