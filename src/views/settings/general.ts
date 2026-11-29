// 설정 창 일반 탭: 언어(F10)·테마(F11)·알림과 허용 안내(F8, 항상 표시)·기본 저장 폴더(F9).
// 값은 settingsUpdate 로만 바꾸고 화면은 store 상태(settings:changed·settingsSaved)로 그린다.
// 설정 탭 4개가 함께 쓰는 헬퍼(문구 적용·명령 실패 전달·설정 저장)도 이 파일에 둔다.
import type { CommandName } from '../../ipc';
import type { AppState } from '../../store';
import type { Language, SettingsPatch, Theme } from '../../types';
import type { MountView, Translate, ViewCtx } from '../ctx';

/** `<group>.<code>` 문구. 카탈로그에 없으면(t 가 키를 그대로 돌려줌) "알 수 없는 오류 (code)". */
export function errorText(t: Translate, group: string, code: string, params?: Record<string, string | number>): string {
  const key = `${group}.${code}`;
  const text = t(key, params);
  return text === key ? t('error.unknown', { code }) : text;
}

/** 설정 거부 문구 — 거부된 JSON 키가 이 입력칸(key)이면 문구, 아니면 빈 문자열. */
export function fieldError(t: Translate, error: AppState['settingsError'], key: string): string {
  return error?.key === key ? errorText(t, 'settingsError', error.code) : '';
}

/** `data-i18n="<key>"` 요소의 글자를 현재 언어로 다시 쓴다(언어 즉시 반영, F10). */
export function applyTexts(root: ParentNode, t: Translate): void {
  root.querySelectorAll<HTMLElement>('[data-i18n]').forEach((el) => {
    el.textContent = t(el.dataset.i18n ?? '');
  });
}

/** 빈 문구면 숨긴다. */
export function showNote(el: HTMLElement, text: string): void {
  el.textContent = text;
  el.hidden = text === '';
}

export function byId<T extends HTMLElement>(root: ParentNode, id: string): T {
  return root.querySelector<T>(`#${id}`)!;
}

/** 명령 실패를 store 로 넘기는 rejection 처리기. CommandError 가 아니면 버그이므로 다시 던진다. */
export function failWith(ctx: ViewCtx, command: CommandName): (e: unknown) => void {
  return (e) => {
    if (!(e instanceof ctx.ipc.CommandError)) throw e;
    ctx.dispatch({ kind: 'commandFailed', command, error: { code: e.code, detail: e.detail } });
  };
}

/** 즉시 저장(F9). 성공은 Rust 가 돌려준 값으로, 거부·저장 실패는 commandFailed 로 store 가 나눈다. */
export function saveSettings(ctx: ViewCtx, patch: SettingsPatch): void {
  ctx.ipc
    .settingsUpdate(patch)
    .then((settings) => ctx.dispatch({ kind: 'settingsSaved', settings }), failWith(ctx, 'settingsUpdate'));
}

const MARKUP = `
<section class="set-panel" id="spanel-general" role="tabpanel">
  <div class="form">
    <span class="lbl" data-i18n="settings.language"></span>
    <div class="field"><select id="set-language">
      <option value="ko" data-i18n="settings.language.ko"></option>
      <option value="en" data-i18n="settings.language.en"></option>
    </select></div>

    <span class="lbl" data-i18n="settings.theme"></span>
    <div class="field"><span class="seg" id="set-theme">
      <label><input type="radio" name="theme" value="system"><span data-i18n="settings.theme.system"></span></label>
      <label><input type="radio" name="theme" value="light"><span data-i18n="settings.theme.light"></span></label>
      <label><input type="radio" name="theme" value="dark"><span data-i18n="settings.theme.dark"></span></label>
    </span></div>

    <span class="lbl" data-i18n="settings.notify"></span>
    <div class="field">
      <label><input type="checkbox" id="set-notify"> <span data-i18n="settings.notify.desc"></span></label>
      <p class="note" id="notify-denied-note" data-i18n="settings.notify.note"></p>
    </div>

    <span class="lbl" data-i18n="settings.saveDir"></span>
    <div class="field">
      <code id="set-save-path"></code>
      <button class="btn" id="btn-set-change-folder" data-i18n="common.change"></button>
      <p class="note warn-text" id="set-save-path-error" hidden></p>
    </div>
  </div>
</section>`;

export const mountGeneral: MountView = (root, ctx) => {
  root.innerHTML = MARKUP;
  const language = byId<HTMLSelectElement>(root, 'set-language');
  const themes = root.querySelectorAll<HTMLInputElement>('input[name="theme"]');
  const notify = byId<HTMLInputElement>(root, 'set-notify');
  const savePath = byId(root, 'set-save-path');
  const savePathError = byId(root, 'set-save-path-error');

  language.addEventListener('change', () => saveSettings(ctx, { language: language.value as Language }));
  themes.forEach((radio) =>
    radio.addEventListener('change', () => saveSettings(ctx, { theme: radio.value as Theme })),
  );
  notify.addEventListener('change', () => saveSettings(ctx, { notify: notify.checked }));
  byId(root, 'btn-set-change-folder').addEventListener('click', () => {
    ctx.native.pickFolder(savePath.title || undefined).then(
      (dir) => {
        if (dir !== null) saveSettings(ctx, { saveDir: dir });
      },
      (e) => ctx.ipc.logUi('error', `view=settings.general op=pickFolder error=${String(e)}`),
    );
  });

  return {
    update(state) {
      const s = state.settings;
      applyTexts(root, ctx.t);
      language.value = s.language;
      themes.forEach((radio) => {
        radio.checked = radio.value === s.theme;
      });
      notify.checked = s.notify;
      savePath.textContent = s.saveDir;
      savePath.title = s.saveDir;
      showNote(savePathError, fieldError(ctx.t, state.settingsError, 'saveDir'));
    },
  };
};
