// 설정 창 다운로드 기본값 탭(F9): 기본 포맷·자막·썸네일·구조화 폴더·최대 N·단일 영상만.
// 거부(OutOfRange·Invalid)는 입력칸 아래 문구. 최대 N 범위(1~999)는 Rust 가 판정한다 — 여기서는 정수가 아닌 값만 거른다.
import type { FormatInfo, SubtitleFormat } from '../../types';
import type { MountView, Translate } from '../ctx';
import { applyTexts } from '../dom';
import { byId, fieldError, saveSettings, showNote } from './general';

/** 최대 N 입력값 → 정수(범위는 보지 않음), 정수가 아니면 null(F9 T9.4). */
export function parseMaxN(raw: string): number | null {
  const n = Number(raw);
  return raw.trim() !== '' && Number.isInteger(n) ? n : null;
}

/** 포맷 목록을 영상·음원 묶음으로(목록 순서 유지). */
export function groupFormats(formats: FormatInfo[]): Record<FormatInfo['kind'], FormatInfo[]> {
  return {
    video: formats.filter((f) => f.kind === 'video'),
    audio: formats.filter((f) => f.kind === 'audio'),
  };
}

const MARKUP = `
<section class="set-panel" id="spanel-defaults" role="tabpanel">
  <p class="desc" id="defaults-desc" data-i18n="settings.defaults.desc"></p>
  <div class="form">
    <span class="lbl" data-i18n="settings.defaultFormat"></span>
    <div class="field"><select id="set-default-format">
      <optgroup id="set-format-video"></optgroup>
      <optgroup id="set-format-audio"></optgroup>
    </select></div>

    <span class="lbl" data-i18n="settings.subs"></span>
    <div class="field">
      <label><input type="checkbox" id="set-subs"> <span data-i18n="options.subs"></span></label>
      <input type="text" id="set-subs-lang">
      <select id="set-subs-format"><option value="srt">srt</option><option value="vtt">vtt</option></select>
      <p class="note warn-text" id="set-subs-lang-error" hidden></p>
      <p class="note" data-i18n="settings.subs.note"></p>
    </div>

    <span class="lbl" data-i18n="settings.thumbnail"></span>
    <div class="field"><label><input type="checkbox" id="set-thumbnail"> <span data-i18n="settings.thumbnail.desc"></span></label></div>

    <span class="lbl" data-i18n="settings.folder"></span>
    <div class="field"><label><input type="checkbox" id="set-structured"> <span data-i18n="options.structured"></span></label></div>

    <span class="lbl" data-i18n="settings.playlist"></span>
    <div class="field">
      <label><span data-i18n="settings.maxN.before"></span> <input type="number" id="set-max-n" min="1" max="999"> <span data-i18n="settings.maxN.after"></span></label>
      <label><input type="checkbox" id="set-single-only"> <span data-i18n="options.singleOnly"></span></label>
      <p class="note warn-text" id="set-max-n-error" hidden></p>
    </div>
  </div>
</section>`;

type FormatGroups = Record<FormatInfo['kind'], HTMLOptGroupElement>;

/** 포맷 목록은 bootstrap 뒤 바뀌지 않으므로 옵션은 한 번만 만들고(열린 목록을 다시 그리지 않게) 묶음 이름만 매번 쓴다. */
function fillFormats(groups: FormatGroups, formats: FormatInfo[], t: Translate): void {
  const kinds = ['video', 'audio'] as const;
  if (groups.video.childElementCount + groups.audio.childElementCount === 0) {
    const grouped = groupFormats(formats);
    kinds.forEach((kind) =>
      grouped[kind].forEach((f) => {
        const option = groups[kind].appendChild(document.createElement('option'));
        option.value = f.id;
        option.dataset.i18n = `format.${f.id}`;
      }),
    );
  }
  kinds.forEach((kind) => (groups[kind].label = t(`format.group.${kind}`)));
}

export const mountDefaults: MountView = (root, ctx) => {
  root.innerHTML = MARKUP;
  const format = byId<HTMLSelectElement>(root, 'set-default-format');
  const groups: FormatGroups = { video: byId(root, 'set-format-video'), audio: byId(root, 'set-format-audio') };
  const subs = byId<HTMLInputElement>(root, 'set-subs');
  const subsLang = byId<HTMLInputElement>(root, 'set-subs-lang');
  const subsFormat = byId<HTMLSelectElement>(root, 'set-subs-format');
  const maxN = byId<HTMLInputElement>(root, 'set-max-n');
  const checks: Record<'thumbnail' | 'structured' | 'singleOnly', HTMLInputElement> = {
    thumbnail: byId(root, 'set-thumbnail'),
    structured: byId(root, 'set-structured'),
    singleOnly: byId(root, 'set-single-only'),
  };
  format.addEventListener('change', () => saveSettings(ctx, { defaultFormat: format.value as FormatInfo['id'] }));
  const saveSubtitles = () =>
    saveSettings(ctx, {
      subtitles: { enabled: subs.checked, lang: subsLang.value.trim(), format: subsFormat.value as SubtitleFormat },
    });
  [subs, subsLang, subsFormat].forEach((el) => el.addEventListener('change', saveSubtitles));
  const checkKeys = Object.keys(checks) as (keyof typeof checks)[];
  checkKeys.forEach((key) =>
    checks[key].addEventListener('change', () => saveSettings(ctx, { [key]: checks[key].checked })),
  );
  maxN.addEventListener('change', () => {
    const n = parseMaxN(maxN.value);
    if (n !== null) saveSettings(ctx, { maxN: n });
    else ctx.dispatch({ kind: 'commandFailed', command: 'settingsUpdate', error: { code: 'OutOfRange', detail: 'maxN' } });
  });

  return {
    update(state) {
      const s = state.settings;
      fillFormats(groups, state.formats, ctx.t);
      applyTexts(root, ctx.t);
      subsLang.setAttribute('aria-label', ctx.t('options.subsLang'));
      subsFormat.setAttribute('aria-label', ctx.t('options.subsFormat'));
      format.value = s.defaultFormat;
      subs.checked = s.subtitles.enabled;
      subsFormat.value = s.subtitles.format;
      // 입력 중인 칸은 덮어쓰지 않는다(거부돼도 사용자가 친 값을 남긴다).
      if (document.activeElement !== subsLang) subsLang.value = s.subtitles.lang;
      if (document.activeElement !== maxN) maxN.value = String(s.maxN);
      checkKeys.forEach((key) => (checks[key].checked = s[key]));
      showNote(byId(root, 'set-subs-lang-error'), fieldError(ctx.t, state.settingsError, 'subtitles.lang'));
      showNote(byId(root, 'set-max-n-error'), fieldError(ctx.t, state.settingsError, 'maxN'));
    },
  };
};
