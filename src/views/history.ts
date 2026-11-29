// F7 기록 탭: 목록(최신이 위)·[파인더에서 보기]·[다시 큐에]·[삭제]·[전체 삭제](확인). root = #panel-history(main.ts 소유).
// 목록은 Rust 가 준 state.history 로만 그린다 — 명령 성공 뒤 dispatch, 실패는 commandFailed.
import { formatFinishedAt } from '../format';
import type { Action, AppState } from '../store';
import type { HistoryEntry } from '../types';
import type { MountView, ViewCtx } from './ctx';
import { applyTexts } from './settings/general';

export interface HistoryRow {
  /** [파인더에서 보기] 가 NotFound 였음 → "파일을 찾을 수 없음". */
  missing: boolean;
  /** 실패 기록·파일 없음이면 끈다(prototype h-2·h-missing). */
  canReveal: boolean;
  statusKey: 'history.ok' | 'history.failed';
  badgeKey: string;
}

export function historyRow(entry: HistoryEntry, missingIds: readonly string[]): HistoryRow {
  const missing = missingIds.includes(entry.id);
  return {
    missing,
    canReveal: entry.ok && !missing,
    statusKey: entry.ok ? 'history.ok' : 'history.failed',
    badgeKey: `badge.${entry.format}`,
  };
}

// 고정 문구는 data-i18n — 언어가 바뀌면 update 에서 다시 넣고 행도 다시 그린다(F10).
const TEMPLATE = `
<div class="toolbar">
  <span class="muted" id="history-note" data-i18n="history.note"></span>
  <span class="sum"><button class="btn sm" id="btn-history-clear" data-i18n="history.clearAll"></button></span>
</div>
<div class="toolbar" id="history-clear-confirm" hidden>
  <span class="warn-text" id="history-clear-msg" data-i18n="history.clearConfirm"></span>
  <span class="sum"><button class="btn sm" id="btn-history-clear-cancel" data-i18n="common.cancel"></button>
    <button class="btn sm primary" id="btn-history-clear-confirm" data-i18n="history.clearAll"></button></span>
</div>
<ul class="list" id="history-list"></ul>`;

const ROW = `
<div class="r-main"><div class="r-title"></div><div class="r-sub"><span class="st"></span></div></div>
<div class="r-act"><button class="btn sm" data-act="reveal"></button><button class="btn sm" data-act="requeue"></button><button class="x" data-act="remove">×</button></div>`;

/** CommandError 만 상태로 넘긴다. 그 밖은 버그 — 경계(unhandled rejection)까지 올린다. */
function send(ctx: ViewCtx, call: Promise<Action | void>, target?: string): void {
  call.then(
    (action) => action && ctx.dispatch(action),
    (e: unknown) => {
      if (!(e instanceof ctx.ipc.CommandError)) throw e;
      ctx.dispatch({ kind: 'commandFailed', command: e.command, error: { code: e.code, detail: e.detail }, target });
    },
  );
}

function renderRow(entry: HistoryEntry, missingIds: readonly string[], t: ViewCtx['t']): HTMLLIElement {
  const row = historyRow(entry, missingIds);
  const li = document.createElement('li');
  li.className = 'row';
  li.dataset.id = entry.id;
  li.innerHTML = ROW;
  const title = li.querySelector<HTMLElement>('.r-title')!;
  title.textContent = entry.title;
  title.title = entry.url;
  const badge = document.createElement('span');
  badge.className = 'badge';
  badge.textContent = t(row.badgeKey);
  title.append(badge);
  const sub = li.querySelector<HTMLElement>('.r-sub')!;
  const status = sub.querySelector<HTMLElement>('.st')!;
  status.classList.add(entry.ok ? 'done' : 'fail');
  status.textContent = t(row.statusKey);
  sub.append(`${formatFinishedAt(entry.finishedAt)} · `);
  if (row.missing) {
    const note = document.createElement('span');
    note.className = 'warn-text';
    note.textContent = t('historyError.NotFound');
    sub.append(note, ` ${t('history.missingHint')}`);
  } else {
    sub.append(entry.path);
  }
  const [reveal, requeue, remove] = li.querySelectorAll<HTMLButtonElement>('[data-act]');
  reveal.textContent = t('history.reveal');
  reveal.disabled = !row.canReveal;
  requeue.textContent = t('history.requeue');
  remove.setAttribute('aria-label', t('history.delete'));
  return li;
}

export const mountHistory: MountView = (root, ctx) => {
  const { t, ipc } = ctx;
  root.innerHTML = TEMPLATE;
  const $ = <T extends HTMLElement>(id: string) => root.querySelector<T>(`#${id}`)!;
  const list = $<HTMLUListElement>('history-list');
  const clear = $<HTMLButtonElement>('btn-history-clear');
  const confirm = $('history-clear-confirm');

  clear.addEventListener('click', () => (confirm.hidden = false));
  $('btn-history-clear-cancel').addEventListener('click', () => (confirm.hidden = true));
  $('btn-history-clear-confirm').addEventListener('click', () => {
    confirm.hidden = true;
    send(ctx, ipc.historyClear().then((): Action => ({ kind: 'historyCleared' })));
  });
  list.addEventListener('click', (e) => {
    const button = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-act]');
    const id = button?.closest<HTMLElement>('li')?.dataset.id;
    if (!button || id === undefined) return;
    if (button.dataset.act === 'reveal') send(ctx, ipc.historyReveal(id), id);
    if (button.dataset.act === 'requeue') send(ctx, ipc.historyRequeue(id).then((result): Action => ({ kind: 'enqueued', result })));
    if (button.dataset.act === 'remove') send(ctx, ipc.historyRemove(id).then((): Action => ({ kind: 'historyRemoved', id })));
  });

  let shown: Pick<AppState, 'history' | 'missingHistory'> | null = null;
  let lang = '';
  return {
    update(state) {
      const relabel = state.settings.language !== lang;
      if (relabel) {
        lang = state.settings.language;
        applyTexts(root, t);
      }
      if (!relabel && shown && shown.history === state.history && shown.missingHistory === state.missingHistory) return;
      shown = state;
      list.replaceChildren(...state.history.map((entry) => renderRow(entry, state.missingHistory, t)));
      clear.disabled = state.history.length === 0;
      if (clear.disabled) confirm.hidden = true;
    },
  };
};
