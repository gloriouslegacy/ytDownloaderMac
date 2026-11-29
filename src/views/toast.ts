// 창 하단 토스트(F7 기록·F9 설정 저장 실패·메인 창 설정 거부): state.toast·toastError 를 4초 보이고 toastDismissed.
// 타이머만 view, 상태 제거는 dispatch. mount 는 한 번 — 언어 변경(F10)은 update 에서 문구를 다시 넣는다.
import { codeText } from '../i18n';
import type { AppState, ToastKind } from '../store';
import type { MountView, Translate } from './ctx';
import { languageWatch } from './dom';

export const TOAST_MS = 4000;

export const toastKey = (kind: ToastKind): string => `toast.${kind}`;

/** 보일 문구(없으면 null). toast·toastError 가 함께 있으면 toastError(설정 거부) 하나만. */
export function toastText(state: Pick<AppState, 'toast' | 'toastError'>, t: Translate): string | null {
  if (state.toastError) return codeText(state.toastError.group, { ...state.toastError.error });
  return state.toast === null ? null : t(toastKey(state.toast));
}

const TEMPLATE = `
<div class="toast" id="toast" role="status" hidden>
  <span id="toast-text"></span>
  <button class="x" id="btn-toast-close">×</button>
</div>`;

export const mountToast: MountView = (root, ctx) => {
  root.innerHTML = TEMPLATE;
  const $ = (id: string) => root.querySelector<HTMLElement>(`#${id}`)!;
  const dismiss = () => ctx.dispatch({ kind: 'toastDismissed' });
  $('btn-toast-close').addEventListener('click', dismiss);

  let shown: Pick<AppState, 'toast' | 'toastError'> = { toast: null, toastError: null };
  const langChanged = languageWatch();
  let timer: ReturnType<typeof setTimeout> | undefined;
  return {
    update(state) {
      const relabel = langChanged(state);
      if (relabel) {
        $('btn-toast-close').setAttribute('aria-label', ctx.t('common.close'));
      }
      const same = state.toast === shown.toast && state.toastError === shown.toastError;
      if (same && !relabel) return;
      const text = toastText(state, ctx.t);
      $('toast').hidden = text === null;
      if (text !== null) $('toast-text').textContent = text;
      // 언어만 바뀌었으면 떠 있는 토스트의 4초 타이머는 그대로 둔다.
      if (same) return;
      shown = state;
      clearTimeout(timer);
      if (text !== null) timer = setTimeout(dismiss, TOAST_MS);
    },
  };
};
