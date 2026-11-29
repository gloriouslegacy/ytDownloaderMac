// F13 종료 확인 모달: app:close-requested(state.closeRequested) → [취소] closeDismissed / [종료] app_quit. root = 창 덮개 자리(main.ts 소유).
// 문구는 data-i18n 으로 두고 언어가 바뀌면 update 에서 다시 넣는다(F10).
import type { MountView } from './ctx';
import { applyTexts, languageWatch, reportCommandError } from './dom';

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
  root.innerHTML = TEMPLATE;
  const $ = (id: string) => root.querySelector<HTMLElement>(`#${id}`)!;

  $('btn-quit-cancel').addEventListener('click', () => ctx.dispatch({ kind: 'closeDismissed' }));
  $('btn-quit-confirm').addEventListener('click', () =>
    ctx.ipc.appQuit().catch((e: unknown) => reportCommandError(ctx, e)),
  );

  const languageChanged = languageWatch();
  return {
    update(state) {
      if (languageChanged(state)) applyTexts(root, ctx.t);
      $('quit-modal').hidden = !state.closeRequested;
    },
  };
};
