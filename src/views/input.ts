// F3 입력 영역: URL 입력창·붙여넣기·드롭·포맷·저장 폴더·옵션 패널·경고. 구조·id 는 prototype/main.html.
// 옵션 칸은 Rust 가 준 설정(state.settings)으로만 그린다 — 바꾸면 settingsUpdate, 실패하면 Rust 값으로 되돌린다.
import type { AppState } from '../store';
import type { Format, FormatInfo, Settings, SettingsPatch, SubtitleFormat, SubtitleOptions, ToolsPhase } from '../types';
import type { MountView, Translate, ViewCtx } from './ctx';

/** 입력창 끝에 줄 단위로 덧붙인다(F3 붙여넣기·드롭). 덧붙일 내용이 비면 그대로. */
export function appendLines(current: string, incoming: string): string {
  if (incoming.trim() === '') return current;
  const sep = current === '' || current.endsWith('\n') ? '' : '\n';
  return current + sep + incoming;
}

/** 드롭 데이터: text/uri-list(`#` 주석 줄 제외) 우선, 없으면 text/plain. */
export function dropText(getData: (type: string) => string): string {
  const uris = getData('text/uri-list')
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line !== '' && !line.startsWith('#'));
  return uris.length > 0 ? uris.join('\n') : getData('text/plain');
}

/** [큐에 추가] 활성: 도구 준비 완료(미설치·교체 중 아님) + 빈 입력 아님 + 추가 요청 중 아님. */
export function canEnqueue(text: string, phase: ToolsPhase, busy: boolean): boolean {
  return phase === 'ready' && text.trim() !== '' && !busy;
}

export function isAudioFormat(formats: readonly FormatInfo[], format: string): boolean {
  return formats.some((f) => f.id === format && f.kind === 'audio');
}

const WARN_KEYS = { invalid: 'warn.invalid', duplicate: 'warn.duplicate', unprocessed: 'warn.tooMany' } as const;

/** 마지막 [큐에 추가] 경고 → 0 이 아닌 것만 문구 키·개수로. */
export function warningMessages(w: AppState['urlWarning']): { key: string; count: number }[] {
  if (!w) return [];
  return (Object.keys(WARN_KEYS) as (keyof typeof WARN_KEYS)[])
    .filter((k) => w[k] > 0)
    .map((k) => ({ key: WARN_KEYS[k], count: w[k] }));
}

const TEMPLATE = `
<section class="input-area" id="input-area">
  <div class="drop" id="drop-zone">
    <textarea id="url-input" data-ta="placeholder=input.placeholder aria-label=input.aria"></textarea>
    <div class="hint" data-t="input.dropHint"></div>
  </div>
  <div class="side">
    <button class="btn" id="btn-paste" data-t="input.paste"></button>
    <select id="format-select" data-ta="aria-label=format.aria"></select>
    <button class="btn primary" id="btn-enqueue" data-t="input.enqueue" disabled></button>
  </div>
</section>
<p id="url-warning" class="inline-warn" hidden></p>
<div class="opt-row" id="option-row">
  <span class="muted" data-t="options.saveDir"></span>
  <code id="save-path"></code>
  <button class="btn sm" id="btn-change-folder" data-t="common.change"></button>
</div>
<details id="options-panel">
  <summary id="options-toggle" data-t="options.toggle"></summary>
  <div class="opts">
    <span><label><input type="checkbox" id="opt-subs"> <span data-t="options.subs"></span></label>
      <input type="text" id="opt-subs-lang" data-ta="aria-label=options.subsLang">
      <select id="opt-subs-format" data-ta="aria-label=options.subsFormat"><option value="srt">srt</option><option value="vtt">vtt</option></select>
      <span id="subs-audio-note" class="muted" data-t="options.subsAudioNote" hidden></span></span>
    <label><input type="checkbox" id="opt-thumbnail"> <span data-t="options.thumbnail"></span></label>
    <label><input type="checkbox" id="opt-structured"> <span data-t="options.structured"></span></label>
    <label><span data-t="options.maxN.before"></span> <input type="number" id="opt-max-n" min="1" max="999"> <span data-t="options.maxN.after"></span></label>
    <label><input type="checkbox" id="opt-single-only"> <span data-t="options.singleOnly"></span></label>
  </div>
</details>`;

/** 정적 템플릿(사용자 값 없음)을 root 끝에 붙이고, id 조회·문구 다시 넣기(data-t·data-ta)를 돌려준다. */
function mountTemplate(root: HTMLElement, html: string) {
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

function elements(el: ReturnType<typeof mountTemplate>['el']) {
  return {
    drop: el('drop-zone'),
    input: el<HTMLTextAreaElement>('url-input'),
    paste: el<HTMLButtonElement>('btn-paste'),
    format: el<HTMLSelectElement>('format-select'),
    enqueue: el<HTMLButtonElement>('btn-enqueue'),
    warning: el('url-warning'),
    savePath: el('save-path'),
    changeFolder: el<HTMLButtonElement>('btn-change-folder'),
    subs: el<HTMLInputElement>('opt-subs'),
    subsLang: el<HTMLInputElement>('opt-subs-lang'),
    subsFormat: el<HTMLSelectElement>('opt-subs-format'),
    audioNote: el('subs-audio-note'),
    thumbnail: el<HTMLInputElement>('opt-thumbnail'),
    structured: el<HTMLInputElement>('opt-structured'),
    maxN: el<HTMLInputElement>('opt-max-n'),
    singleOnly: el<HTMLInputElement>('opt-single-only'),
  };
}
type Els = ReturnType<typeof elements>;

/** 명령 실패(CommandError)는 store 로 넘긴다. 그 밖은 예상 못 한 버그라 그대로 던진다. */
function reportCommandError(ctx: ViewCtx, err: unknown): void {
  if (!(err instanceof ctx.ipc.CommandError)) throw err;
  ctx.dispatch({ kind: 'commandFailed', command: err.command, error: { code: err.code, detail: err.detail } });
}

/** 플러그인(클립보드·폴더 대화상자) 실패: 보여줄 문구가 없어 로그로만 남긴다. */
function logWarn(ctx: ViewCtx, op: string, err: unknown): void {
  void ctx.ipc.logUi('warn', `view=input op=${op} error=${String(err)}`);
}

function fillFormats(select: HTMLSelectElement, formats: readonly FormatInfo[]): void {
  for (const kind of ['video', 'audio'] as const) {
    const group = document.createElement('optgroup');
    group.dataset.ta = `label=format.group.${kind}`;
    for (const f of formats.filter((x) => x.kind === kind)) {
      const option = new Option('', f.id);
      option.dataset.t = `format.${f.id}`;
      group.append(option);
    }
    select.append(group);
  }
}

/** 입력 중인 글자 칸은 덮지 않는다(실패 되돌림은 force). 자막 체크는 refreshSubs 가 그린다. */
function renderSettings(e: Els, s: Settings, force: boolean): void {
  e.savePath.textContent = s.saveDir;
  e.savePath.title = s.saveDir;
  e.format.value = s.defaultFormat;
  e.subsFormat.value = s.subtitles.format;
  e.thumbnail.checked = s.thumbnail;
  e.structured.checked = s.structured;
  e.singleOnly.checked = s.singleOnly;
  if (force || document.activeElement !== e.subsLang) e.subsLang.value = s.subtitles.lang;
  if (force || document.activeElement !== e.maxN) e.maxN.value = String(s.maxN);
}

function renderWarning(p: HTMLElement, w: AppState['urlWarning'], t: Translate): void {
  const messages = warningMessages(w);
  p.hidden = messages.length === 0;
  p.textContent = messages.map((m) => t(m.key, { count: m.count })).join(' · ');
}

function bindInput(e: Els, ctx: ViewCtx, append: (text: string) => void, enqueue: () => Promise<void>): void {
  e.paste.addEventListener('click', () => {
    ctx.native.readClipboardText().then(append, (err: unknown) => logWarn(ctx, 'readClipboard', err));
  });
  e.drop.addEventListener('dragover', (ev) => {
    ev.preventDefault();
    e.drop.classList.add('drag');
  });
  e.drop.addEventListener('dragleave', () => e.drop.classList.remove('drag'));
  e.drop.addEventListener('drop', (ev) => {
    ev.preventDefault();
    e.drop.classList.remove('drag');
    const data = ev.dataTransfer;
    if (data) append(dropText((type) => data.getData(type)));
  });
  e.enqueue.addEventListener('click', () => void enqueue());
}

function bindOptions(e: Els, ctx: ViewCtx, current: () => Settings, save: (patch: SettingsPatch) => void): void {
  const subs = (patch: Partial<SubtitleOptions>) => save({ subtitles: { ...current().subtitles, ...patch } });
  e.format.addEventListener('change', () => save({ defaultFormat: e.format.value as Format }));
  e.subs.addEventListener('change', () => subs({ enabled: e.subs.checked }));
  e.subsLang.addEventListener('change', () => subs({ lang: e.subsLang.value }));
  e.subsFormat.addEventListener('change', () => subs({ format: e.subsFormat.value as SubtitleFormat }));
  e.thumbnail.addEventListener('change', () => save({ thumbnail: e.thumbnail.checked }));
  e.structured.addEventListener('change', () => save({ structured: e.structured.checked }));
  e.singleOnly.addEventListener('change', () => save({ singleOnly: e.singleOnly.checked }));
  e.maxN.addEventListener('change', () => save({ maxN: e.maxN.valueAsNumber }));
  e.changeFolder.addEventListener('click', () => {
    ctx.native.pickFolder(current().saveDir).then(
      (dir) => dir !== null && save({ saveDir: dir }),
      (err: unknown) => logWarn(ctx, 'pickFolder', err),
    );
  });
}

/** [큐에 추가]: 결과의 remainingText 로 입력창을 바꾸고 경고는 store(enqueued)로. */
function enqueueAction(e: Els, ctx: ViewCtx, setBusy: (on: boolean) => void): () => Promise<void> {
  return async () => {
    setBusy(true);
    try {
      const result = await ctx.ipc.queueAdd(e.input.value, e.format.value as Format);
      e.input.value = result.remainingText;
      ctx.dispatch({ kind: 'enqueued', result });
    } catch (err) {
      reportCommandError(ctx, err);
    } finally {
      setBusy(false);
    }
  };
}

/** 옵션 변경 = 설정 다운로드 기본값 저장. 거부는 메인 창 토스트(설정 거부 문구), 저장 실패는 기존 토스트. 실패하면 revert 로 Rust 값을 다시 그린다. */
function saveAction(ctx: ViewCtx, revert: () => void): (patch: SettingsPatch) => void {
  return (patch) =>
    void ctx.ipc.settingsUpdate(patch).then(
      (settings) => ctx.dispatch({ kind: 'settingsSaved', settings }),
      (err: unknown) => {
        if (err instanceof ctx.ipc.CommandError && err.code !== 'SaveFailed') {
          ctx.dispatch({ kind: 'toastError', group: 'settingsError', error: { code: err.code, detail: err.detail } });
        } else reportCommandError(ctx, err);
        revert();
      },
    );
}

export const mountInput: MountView = (root, ctx) => {
  const view = mountTemplate(root, TEMPLATE);
  const e = elements(view.el);
  let state!: AppState; // main 이 mount 직후 update 를 부른다는 전제
  let busy = false;
  let lang: string | undefined;
  let shown: Settings | undefined;

  const refreshButtons = () => {
    e.enqueue.disabled = !canEnqueue(e.input.value, state.tools.phase, busy);
    e.paste.disabled = busy;
  };
  const refreshSubs = () => {
    const audio = isAudioFormat(state.formats, e.format.value);
    for (const c of [e.subs, e.subsLang, e.subsFormat]) c.disabled = audio;
    e.subs.checked = !audio && state.settings.subtitles.enabled;
    e.audioNote.hidden = !audio;
  };
  const showSettings = (s: Settings, force: boolean) => {
    renderSettings(e, s, force);
    shown = s;
    refreshSubs();
  };
  const setBusy = (on: boolean) => {
    busy = on;
    e.input.readOnly = on;
    refreshButtons();
  };
  // shortcut: 추가 요청 중(수 ms)에 들어온 붙여넣기·드롭은 버린다(결과가 입력창을 덮으므로), 요청이 느려지면 다시 본다
  const append = (text: string) => {
    if (busy) return;
    e.input.value = appendLines(e.input.value, text);
    refreshButtons();
  };

  e.input.addEventListener('input', refreshButtons);
  e.format.addEventListener('change', refreshSubs);
  bindInput(e, ctx, append, enqueueAction(e, ctx, setBusy));
  bindOptions(e, ctx, () => state.settings, saveAction(ctx, () => showSettings(state.settings, true)));

  return {
    update(next) {
      state = next;
      if (e.format.options.length === 0) fillFormats(e.format, next.formats);
      if (next.settings.language !== lang) {
        lang = next.settings.language;
        view.relabel(ctx.t);
      }
      if (next.settings !== shown) showSettings(next.settings, false);
      renderWarning(e.warning, next.urlWarning, ctx.t);
      refreshButtons();
    },
  };
};
