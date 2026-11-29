// 메인 창 배너 3종: 도구 준비(F1, tools.phase) · 새 버전(F12) · 저장 폴더 쓰기 불가(F3). root = 배너 자리(main.ts 소유).
// "준비 완료" 3초 표시만 view 타이머. 배너 상태 진실은 store(tools·banners).
import { toolErrorText } from '../i18n';
import type { AppState } from '../store';
import type { ToolId, ToolsPhase, ToolsState } from '../types';
import type { MountView, ViewCtx } from './ctx';
import { applyTexts } from './settings/general';

export const READY_MS = 3000;

/** 도구 배너 모양. ready = "준비 완료" 3초(그 뒤 view 가 hidden 으로). */
export type SetupMode = 'hidden' | 'progress' | 'ready' | 'failed';

/** 배너가 떠 있던 중에 ready 가 오면 "준비 완료". 시작부터 ready·자동 업데이트(updating)는 배너 없음. */
export function nextSetupMode(prev: SetupMode, phase: ToolsPhase): SetupMode {
  switch (phase) {
    case 'missing':
    case 'installing':
      return 'progress';
    case 'failed':
      return 'failed';
    case 'updating':
      return prev === 'progress' || prev === 'failed' ? 'progress' : 'hidden';
    case 'ready':
      return prev === 'hidden' ? 'hidden' : 'ready';
  }
}

export type ToolRowStatus = 'done' | 'waiting' | 'progress' | 'failed';
export interface ToolRow {
  label: string;
  percent: number;
  status: ToolRowStatus;
}

// 도구 이름은 고유명사라 번역하지 않는다(prototype banner-setup 행 라벨).
const ROWS: { label: string; ids: ToolId[] }[] = [
  { label: 'yt-dlp', ids: ['ytdlp'] },
  { label: 'ffmpeg · ffprobe', ids: ['ffmpeg', 'ffprobe'] },
  { label: 'deno', ids: ['deno'] },
];

/** 진행 값이 없고 버전이 있으면(이미 설치) 100. 실패 도구는 error.detail 앞부분(`ffmpeg` · `ffmpeg:404`). */
export function toolRows(tools: ToolsState): ToolRow[] {
  const failedTool = tools.phase === 'failed' ? tools.error?.detail?.split(':')[0] : undefined;
  return ROWS.map(({ label, ids }) => {
    const known = ids
      .map((id) => tools.progress[id] ?? (tools.versions[id] ? 100 : undefined))
      .filter((v): v is number => v !== undefined);
    const percent = Math.min(100, known.reduce((sum, v) => sum + v, 0) / ids.length);
    const status: ToolRowStatus = ids.some((id) => id === failedTool)
      ? 'failed'
      : percent >= 100
        ? 'done'
        : known.length === 0
          ? 'waiting'
          : 'progress';
    return { label, percent, status };
  });
}

// 고정 문구는 data-i18n(언어가 바뀌면 update 에서 다시 넣음), 값이 든 문구는 render 마다 다시 넣는다(F10).
const TEMPLATE = `
<div id="banner-setup" class="banner" hidden>
  <div class="grow">
    <b id="setup-title" data-i18n="banner.setup.title"></b> <span class="muted" id="setup-desc" data-i18n="banner.setup.desc"></span>
    <div id="setup-progress"></div>
    <p id="setup-done" style="margin:6px 0 0" hidden><b id="setup-done-title" data-i18n="banner.setup.ready"></b> <span class="muted" id="setup-done-msg" data-i18n="banner.setup.readyDesc"></span></p>
    <p class="warn-text" id="setup-fail" style="margin:6px 0 0" hidden></p>
  </div>
  <button class="btn sm" id="btn-setup-retry" data-i18n="common.retry" hidden></button>
</div>
<div id="banner-update" class="banner" hidden>
  <div class="grow"><b id="update-text"></b> <span class="muted" id="update-current"></span></div>
  <button class="btn sm" id="btn-open-release" data-i18n="banner.update.open"></button>
  <button class="x" id="btn-update-close">×</button>
</div>
<div id="banner-folder" class="banner warn" hidden>
  <div class="grow"><b class="warn-text" id="folder-text"></b> <span class="muted" id="folder-hint" data-i18n="banner.folder.hint"></span></div>
  <button class="btn sm" id="btn-banner-change-folder" data-i18n="banner.folder.change"></button>
</div>`;

function renderToolRow(row: ToolRow, t: ViewCtx['t']): HTMLDivElement {
  const div = document.createElement('div');
  div.className = 'tool';
  div.innerHTML = '<span></span><div class="bar"><i></i></div><span></span>';
  const [label, status] = div.querySelectorAll('span');
  label.textContent = row.label;
  div.querySelector('i')!.style.width = `${row.percent}%`;
  status.className = row.status === 'failed' ? 'warn-text' : 'muted';
  status.textContent = row.status === 'progress' ? `${Math.floor(row.percent)}%` : t(`tool.status.${row.status}`);
  return div;
}

/** 명령 아닌 플러그인 실패(브라우저·폴더 대화상자)는 표시할 칸이 없어 log_ui 로 남긴다. */
function logFail(ctx: ViewCtx, op: string, e: unknown): void {
  void ctx.ipc.logUi('warn', `view=banners op=${op} error=${String(e)}`);
}

function commandFail(ctx: ViewCtx, e: unknown): void {
  if (!(e instanceof ctx.ipc.CommandError)) throw e;
  ctx.dispatch({ kind: 'commandFailed', command: e.command, error: { code: e.code, detail: e.detail } });
}

type Get = (id: string) => HTMLElement;
type Render = (state: AppState) => void;

/** F1 도구 배너: 진행·실패+[재시도]·"준비 완료" 3초. */
function setupBanner($: Get, ctx: ViewCtx): Render {
  const { t } = ctx;
  let mode: SetupMode = 'hidden';
  let readyTimer: ReturnType<typeof setTimeout> | undefined;
  $('btn-setup-retry').addEventListener('click', () => ctx.ipc.toolsInstall().catch((e: unknown) => commandFail(ctx, e)));

  return ({ tools }) => {
    const next = nextSetupMode(mode, tools.phase);
    if (next === 'ready' && mode !== 'ready') {
      readyTimer = setTimeout(() => {
        mode = 'hidden';
        $('banner-setup').hidden = true;
      }, READY_MS);
    } else if (next !== 'ready') {
      clearTimeout(readyTimer);
    }
    mode = next;
    $('banner-setup').hidden = mode === 'hidden';
    if (mode === 'hidden') return;
    $('setup-progress').replaceChildren(...toolRows(tools).map((row) => renderToolRow(row, t)));
    $('setup-done').hidden = mode !== 'ready';
    $('setup-fail').hidden = $('btn-setup-retry').hidden = mode !== 'failed';
    if (mode === 'failed' && tools.error) {
      $('setup-fail').textContent = t('banner.setup.failed', { reason: toolErrorText(tools.error) });
    }
  };
}

/** F12 새 버전 배너 + [릴리스 페이지 열기]. */
function updateBanner($: Get, ctx: ViewCtx): Render {
  const { t } = ctx;
  let update: AppState['banners']['update'] = null;
  /** × 로 닫은 버전 — 화면만의 상태(store 에 닫기 액션 없음). 다른 버전이 오면 다시 보인다. */
  let dismissed: string | null = null;
  $('btn-open-release').addEventListener('click', () => {
    if (update) ctx.native.openExternal(update.url).catch((e: unknown) => logFail(ctx, 'openExternal', e));
  });
  $('btn-update-close').addEventListener('click', () => {
    dismissed = update?.version ?? null;
    $('banner-update').hidden = true;
  });

  return (state) => {
    update = state.banners.update;
    $('banner-update').hidden = !update || update.version === dismissed;
    if (!update) return;
    $('update-text').textContent = t('banner.update', { version: update.version });
    $('update-current').textContent = t('banner.update.current', { version: state.appVersion });
  };
}

/** F3 저장 폴더 쓰기 불가 배너 + [폴더 변경…](settings_update saveDir). */
function folderBanner($: Get, ctx: ViewCtx): Render {
  let saveDir = '';
  $('btn-banner-change-folder').addEventListener('click', async () => {
    const picked = await ctx.native.pickFolder(saveDir).catch((e: unknown) => logFail(ctx, 'pickFolder', e));
    if (!picked) return;
    ctx.ipc.settingsUpdate({ saveDir: picked }).then(
      (settings) => ctx.dispatch({ kind: 'settingsSaved', settings }),
      (e: unknown) => commandFail(ctx, e),
    );
  });

  return (state) => {
    saveDir = state.settings.saveDir;
    const folder = state.banners.folder;
    $('banner-folder').hidden = folder === null;
    if (folder !== null) $('folder-text').textContent = ctx.t('banner.folder', { path: folder });
  };
}

export const mountBanners: MountView = (root, ctx) => {
  root.innerHTML = TEMPLATE;
  const $: Get = (id) => root.querySelector<HTMLElement>(`#${id}`)!;
  const renders = [setupBanner($, ctx), updateBanner($, ctx), folderBanner($, ctx)];
  let lang = '';
  return {
    update(state) {
      if (state.settings.language !== lang) {
        lang = state.settings.language;
        applyTexts(root, ctx.t);
        $('btn-update-close').setAttribute('aria-label', ctx.t('common.close'));
      }
      renders.forEach((render) => render(state));
    },
  };
};
