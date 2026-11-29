// views 공용 DOM 도우미: 정적 템플릿 붙이기·문구 다시 넣기·명령 실패 전달·언어 변화 감시.
import type { AppState } from '../store';
import type { Translate, ViewCtx } from './ctx';

/** 정적 템플릿(사용자 값 없음)을 root 끝에 붙이고, id 조회·문구 다시 넣기(data-t·data-ta)를 돌려준다. */
export function mountTemplate(root: HTMLElement, html: string) {
  const tpl = document.createElement('template');
  tpl.innerHTML = html.trim();
  const nodes = [...tpl.content.children] as HTMLElement[];
  root.append(tpl.content);
  const all = (sel: string) =>
    nodes.flatMap((n) => [...(n.matches(sel) ? [n] : []), ...n.querySelectorAll<HTMLElement>(sel)]);
  return {
    el: <T extends HTMLElement = HTMLElement>(id: string) => all(`#${id}`)[0] as T,
    relabel(t: Translate) {
      all('[data-t]').forEach((e) => (e.textContent = t(e.dataset.t ?? '')));
      all('[data-ta]').forEach((e) =>
        (e.dataset.ta ?? '').split(' ').forEach((pair) => {
          const [attr, key] = pair.split('=');
          e.setAttribute(attr, t(key));
        }),
      );
    },
  };
}

/** `data-i18n="<key>"` 요소의 글자를 현재 언어로 다시 쓴다(언어 즉시 반영, F10). */
export function applyTexts(root: ParentNode, t: Translate): void {
  root.querySelectorAll<HTMLElement>('[data-i18n]').forEach((el) => {
    el.textContent = t(el.dataset.i18n ?? '');
  });
}

/** 명령 실패(CommandError)는 store 로 넘긴다. 그 밖은 예상 못 한 버그라 그대로 던진다. */
export function reportCommandError(ctx: ViewCtx, err: unknown): void {
  if (!(err instanceof ctx.ipc.CommandError)) throw err;
  ctx.dispatch({ kind: 'commandFailed', command: err.command, error: { code: err.code, detail: err.detail } });
}

/** 언어 변화 감시: 돌려준 함수는 지난 호출과 언어가 다를 때(첫 호출 포함) true. */
export function languageWatch(): (state: AppState) => boolean {
  let lang: string | undefined;
  return (state) => {
    if (state.settings.language === lang) return false;
    lang = state.settings.language;
    return true;
  };
}
