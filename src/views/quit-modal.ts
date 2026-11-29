// F13 종료 확인 모달: app:close-requested(state.closeRequested) → [취소] closeDismissed / [종료] app_quit. root = 창 덮개 자리(main.ts 소유).
// 문구는 data-i18n 으로 두고 언어가 바뀌면 update 에서 다시 넣는다(F10).
import type { MountView } from './ctx';
import { applyTexts } from './settings/general';

const TEMPLATE = `
<div class="modal-back" id="quit-modal" hidden>
  <div class="modal" role="dialog" aria-labelledby="quit-title">
    <h2 id="quit-title" data-i18n="quit.title"></h2>
    <p id="quit-body" data-i18n="quit.body"></p>
    <div class="btns">
      <button class="btn" id="btn-quit-cancel" data-i18n="common.cancel"></button>
      <button class="btn primary" id="btn-quit-confirm" data-i18n="quit.confirm"></button>
    </div>
  </div>
</div>`;

export const mountQuitModal: MountView = (root, ctx) => {
  const { ipc } = ctx;
  root.innerHTML = TEMPLATE;
  const $ = (id: string) => root.querySelector<HTMLElement>(`#${id}`)!;

  $('btn-quit-cancel').addEventListener('click', () => ctx.dispatch({ kind: 'closeDismissed' }));
  $('btn-quit-confirm').addEventListener('click', () =>
    ipc.appQuit().catch((e: unknown) => {
      if (!(e instanceof ipc.CommandError)) throw e;
      ctx.dispatch({ kind: 'commandFailed', command: e.command, error: { code: e.code, detail: e.detail } });
    }),
  );

  let lang = '';
  return {
    update(state) {
      if (state.settings.language !== lang) {
        lang = state.settings.language;
        applyTexts(root, ctx.t);
      }
      $('quit-modal').hidden = !state.closeRequested;
    },
  };
};
