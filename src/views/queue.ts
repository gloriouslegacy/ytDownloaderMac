// F4·F6 큐 탭: 툴바(전체 중지↔재개·완료 항목 지우기·요약)와 큐 행(제목·포맷 배지·상태·진행 바·수치·n/m·행 버튼).
// 행은 항목 id 로 재사용하고 바뀐 행만 다시 그린다 — 진행 이벤트마다 버튼을 새로 만들면 누르는 중인 클릭을 잃는다.
import { playlistPosition, progressText } from '../format';
import { codeText } from '../i18n';
import type { AppState } from '../store';
import type { ItemId, QueueItem, QueueProgress, QueueSnapshot } from '../types';
import type { MountView, Translate, ViewCtx } from './ctx';

export type RowAction = 'skip' | 'retry' | 'delete';

/** 상태별 행 버튼(F4). 완료 행의 [파인더에서 보기]는 큐 항목용 명령이 없어 두지 않는다. */
export function rowActions(item: QueueItem): RowAction[] {
  switch (item.state) {
    case 'running':
      return ['skip'];
    case 'failed':
    case 'skipped':
      return ['retry'];
    case 'waiting':
      return ['delete'];
    case 'done':
      return [];
  }
}

/** 상태 배지 옆 한 줄(F4·F6). 진행: 단계 · n/m · 수치, 실패: 사유, 완료: 이미 있음, 대기: 제목 받기 전 안내. */
export function rowDetail(item: QueueItem, p: QueueProgress | undefined, t: Translate): string {
  switch (item.state) {
    case 'running':
      return p ? [t(`stage.${p.stage}`), playlistPosition(p.index, p.count), progressText(p)].filter(Boolean).join(' · ') : '';
    case 'failed':
      return codeText('reason', item.reason);
    case 'done':
      return item.alreadyExists ? t('queue.alreadyExists') : '';
    case 'waiting':
      return item.title === item.url ? t('queue.titlePending') : '';
    case 'skipped':
      return '';
  }
}

/** 툴바 요약 "N개 대기 · N개 진행 · N개 실패"(F4), 중지 상태면 앞에 "중지됨 · ". */
export function summaryText(q: QueueSnapshot, t: Translate): string {
  const summary = t('queue.summary', { ...q.summary });
  return q.paused ? `${t('queue.paused')} · ${summary}` : summary;
}

/** [완료 항목 지우기]는 완료 항목이 있을 때만 켠다(Rust ClearDone 은 완료만 지운다). */
export function canClearDone(q: QueueSnapshot): boolean {
  return q.items.some((item) => item.state === 'done');
}

const ST_CLASS: Record<QueueItem['state'], string> = { waiting: '', running: 'run', done: 'done', failed: 'fail', skipped: '' };
const ACTION_KEY: Record<RowAction, string> = { skip: 'queue.skip', retry: 'common.retry', delete: 'queue.delete' };
const ACTION_COMMAND = { skip: 'queueSkip', retry: 'queueRetry', delete: 'queueRemove' } as const;

const TEMPLATE = `
<section class="panel" id="panel-queue" role="tabpanel">
  <div class="toolbar">
    <button class="btn sm" id="btn-stop-all" data-t="queue.stopAll"></button>
    <button class="btn sm" id="btn-resume" data-t="queue.resume" hidden></button>
    <button class="btn sm" id="btn-clear-done" data-t="queue.clearDone"></button>
    <span class="sum" id="queue-summary"></span>
  </div>
  <ul class="list" id="queue-list"></ul>
</section>`;

const ROW_TEMPLATE = `<div class="r-main"><div class="r-title"><span></span><span class="badge"></span></div>\
<div class="bar"><i></i></div><div class="r-sub"><span class="st"></span><span></span></div></div><div class="r-act"></div>`;

/** 정적 템플릿(사용자 값 없음)을 root 끝에 붙이고, id 조회·문구 다시 넣기(data-t)를 돌려준다. */
function mountTemplate(root: HTMLElement, html: string) {
  const tpl = document.createElement('template');
  tpl.innerHTML = html.trim();
  const nodes = [...tpl.content.children] as HTMLElement[];
  root.append(tpl.content);
  const all = (sel: string) =>
    nodes.flatMap((n) => [...(n.matches(sel) ? [n] : []), ...n.querySelectorAll<HTMLElement>(sel)]);
  return {
    el: <T extends HTMLElement = HTMLElement>(id: string) => all(`#${id}`)[0] as T,
    relabel: (t: Translate) => all('[data-t]').forEach((e) => (e.textContent = t(e.dataset.t ?? ''))),
  };
}

/** 명령 실패(CommandError)는 store 로 넘긴다. 그 밖은 예상 못 한 버그라 그대로 던진다. */
function reportCommandError(ctx: ViewCtx, err: unknown): void {
  if (!(err instanceof ctx.ipc.CommandError)) throw err;
  ctx.dispatch({ kind: 'commandFailed', command: err.command, error: { code: err.code, detail: err.detail } });
}

interface Row {
  li: HTMLLIElement;
  title: HTMLElement;
  titleText: HTMLElement;
  badge: HTMLElement;
  bar: HTMLElement;
  fill: HTMLElement;
  sub: HTMLElement;
  st: HTMLElement;
  detail: HTMLElement;
  act: HTMLElement;
  sig: string;
  actSig: string;
  anim?: Animation;
}

function createRow(id: ItemId): Row {
  const li = document.createElement('li');
  li.className = 'row';
  li.id = `q-${id}`;
  li.innerHTML = ROW_TEMPLATE;
  const [main, act] = li.children as unknown as [HTMLElement, HTMLElement];
  const [title, bar, sub] = main.children as unknown as [HTMLElement, HTMLElement, HTMLElement];
  const [titleText, badge] = title.children as unknown as [HTMLElement, HTMLElement];
  const [st, detail] = sub.children as unknown as [HTMLElement, HTMLElement];
  const fill = bar.firstElementChild as HTMLElement;
  return { li, title, titleText, badge, bar, fill, sub, st, detail, act, sig: '', actSig: '' };
}

/** 진행 바: 퍼센트가 있으면 그 폭, 진행 줄이 없으면 불확정(왕복 애니메이션, F6). */
function renderBar(row: Row, running: boolean, percent: number | undefined): void {
  row.bar.hidden = !running;
  const indeterminate = running && percent === undefined;
  if (!indeterminate) {
    row.anim?.cancel();
    row.anim = undefined;
  }
  if (running) row.fill.style.width = indeterminate ? '40%' : `${percent}%`;
  if (indeterminate) {
    row.anim ??= row.fill.animate([{ transform: 'translateX(-100%)' }, { transform: 'translateX(250%)' }], {
      duration: 1200,
      iterations: Infinity,
    });
  }
}

function renderRow(
  row: Row,
  item: QueueItem,
  p: QueueProgress | undefined,
  t: Translate,
  onAction: (a: RowAction, id: ItemId) => void,
  lang: string,
): void {
  const sig = JSON.stringify([item, p, lang]);
  if (sig === row.sig) return;
  row.sig = sig;
  row.li.dataset.state = item.state;
  row.title.classList.toggle('url', item.title === item.url);
  row.titleText.textContent = item.title;
  row.badge.textContent = t(`badge.${item.format}`);
  renderBar(row, item.state === 'running', p?.percent);
  row.st.className = `st ${ST_CLASS[item.state]}`.trim();
  row.st.textContent = t(`state.${item.state}`);
  row.detail.textContent = rowDetail(item, p, t);
  row.sub.classList.toggle('warn-text', item.state === 'failed');
  const actSig = `${item.state}|${lang}`;
  if (actSig === row.actSig) return;
  row.actSig = actSig;
  row.act.replaceChildren(
    ...rowActions(item).map((action) => {
      const button = document.createElement('button');
      button.className = 'btn sm';
      button.id = `q-${item.id}-${action}`;
      button.textContent = t(ACTION_KEY[action]);
      button.addEventListener('click', () => onAction(action, item.id));
      return button;
    }),
  );
}

export const mountQueue: MountView = (root, ctx) => {
  const view = mountTemplate(root, TEMPLATE);
  const list = view.el('queue-list');
  const stop = view.el<HTMLButtonElement>('btn-stop-all');
  const resume = view.el<HTMLButtonElement>('btn-resume');
  const clearDone = view.el<HTMLButtonElement>('btn-clear-done');
  const summary = view.el('queue-summary');
  const rows = new Map<ItemId, Row>();
  let lang = '';

  const run = (command: Promise<void>) => void command.catch((err: unknown) => reportCommandError(ctx, err));
  const onAction = (action: RowAction, id: ItemId) => run(ctx.ipc[ACTION_COMMAND[action]](id));
  stop.addEventListener('click', () => run(ctx.ipc.queueStopAll()));
  resume.addEventListener('click', () => run(ctx.ipc.queueResume()));
  clearDone.addEventListener('click', () => run(ctx.ipc.queueClearDone()));

  const renderRows = (state: AppState) => {
    const seen = new Set<ItemId>();
    state.queue.items.forEach((item, i) => {
      let row = rows.get(item.id);
      if (!row) rows.set(item.id, (row = createRow(item.id)));
      renderRow(row, item, state.progress[item.id], ctx.t, onAction, lang);
      if (list.children[i] !== row.li) list.insertBefore(row.li, list.children[i] ?? null);
      seen.add(item.id);
    });
    for (const [id, row] of rows) {
      if (seen.has(id)) continue;
      row.anim?.cancel();
      row.li.remove();
      rows.delete(id);
    }
  };

  return {
    update(state) {
      if (state.settings.language !== lang) {
        lang = state.settings.language;
        view.relabel(ctx.t);
      }
      stop.hidden = state.queue.paused;
      resume.hidden = !state.queue.paused;
      clearDone.disabled = !canClearDone(state.queue);
      summary.textContent = summaryText(state.queue, ctx.t);
      renderRows(state);
    },
  };
};
