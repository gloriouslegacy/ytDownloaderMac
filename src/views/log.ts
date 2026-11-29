// F6 로그 패널: 접힘 기본, 펼치면 최근 5,000줄(LogBuffer) 원문, [복사].
// log:lines 는 화면 상태(store)에 없다 — main 이 mountLog 반환값의 append(lines) 로 넘긴다.
import { LogBuffer } from '../logbuf';
import type { MountView, Translate, View } from './ctx';

const TEMPLATE = `
<details class="log" id="log-panel">
  <summary id="log-toggle" data-t="log.title"></summary>
  <pre id="log-text"></pre>
  <div class="toolbar"><button class="btn sm" id="btn-copy-log" data-t="log.copy"></button></div>
</details>`;

const COPIED_MS = 2000;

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

export interface LogView extends View {
  append(lines: readonly string[]): void;
}

export const mountLog = ((root, ctx): LogView => {
  const view = mountTemplate(root, TEMPLATE);
  const panel = view.el<HTMLDetailsElement>('log-panel');
  const text = view.el('log-text');
  const copy = view.el<HTMLButtonElement>('btn-copy-log');
  const buffer = new LogBuffer();
  let lang = '';

  // 접힌 동안은 그리지 않고, 펼칠 때 버퍼 전체를 그린다.
  const render = () => {
    if (panel.open) text.textContent = buffer.text();
  };
  panel.addEventListener('toggle', render);
  copy.addEventListener('click', () => {
    navigator.clipboard.writeText(buffer.text()).then(
      () => {
        copy.textContent = ctx.t('log.copied');
        setTimeout(() => (copy.textContent = ctx.t('log.copy')), COPIED_MS);
      },
      (err: unknown) => {
        // 복구: 텍스트를 선택해 두어 ⌘C 로 복사할 수 있게 한다.
        getSelection()?.selectAllChildren(text);
        void ctx.ipc.logUi('warn', `view=log op=copy error=${String(err)}`);
      },
    );
  });

  return {
    append(lines) {
      buffer.push(lines);
      render();
    },
    update(state) {
      if (state.settings.language === lang) return;
      lang = state.settings.language;
      view.relabel(ctx.t);
    },
  };
}) satisfies MountView;
