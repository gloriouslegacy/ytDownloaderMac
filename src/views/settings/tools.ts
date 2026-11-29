// 설정 창 도구 탭(F2): yt-dlp·ffmpeg·deno 버전, yt-dlp 마지막 확인, [지금 업데이트]·[업데이트], 설치 경로.
// 큐에 진행·대기 항목이 있으면 버튼을 끄고 안내한다(판정·거부 진실은 Rust QueueBusy).
import { formatFinishedAt } from '../../format';
import type { AppState } from '../../store';
import type { QueueSummary, ToolId, ToolsPhase, ToolsTarget } from '../../types';
import type { MountView, Translate } from '../ctx';
import { applyTexts, reportCommandError } from '../dom';
import { byId, errorText, showNote } from './general';

const JUST_NOW_MS = 60_000;

/** 큐에 진행·대기 항목이 있음 → 도구 교체 불가(F2). */
export function queueBusy(summary: QueueSummary): boolean {
  return summary.waiting + summary.running > 0;
}

/** 업데이트 버튼 비활성: 큐 사용 중·설치/업데이트 진행 중·이 창의 요청 대기 중. */
export function updateDisabled(summary: QueueSummary, phase: ToolsPhase, pending: boolean): boolean {
  return pending || queueBusy(summary) || phase === 'installing' || phase === 'updating';
}

/** yt-dlp 마지막 확인 줄. 확인한 적 없으면 빈 문자열, 1분 안이면 "방금 확인". */
export function checkedText(t: Translate, at: number | null | undefined, now: number, fmt: (ms: number) => string): string {
  if (at === null || at === undefined) return '';
  return now - at < JUST_NOW_MS ? t('tools.justChecked') : t('tools.checked', { time: fmt(at) });
}

/** 마지막 수동 업데이트 결과 문구(F2): 최신 → "최신 버전입니다", 실패 → 사유, 교체 완료는 버전·확인 줄로 보인다. */
export function updateResultText(t: Translate, result: AppState['toolsUpdate']): string {
  if (result === null) return '';
  if ('result' in result) return result.result === 'latest' ? t('common.latest') : '';
  const { code, detail } = result.error;
  // Http 의 detail 은 `ffmpeg:404`(engine ToolsError::to_dto).
  const status = detail?.split(':')[1];
  return t('tools.updateFailed', { reason: errorText(t, 'toolError', code, status ? { status } : undefined) });
}

const MARKUP = `
<section class="set-panel" id="spanel-tools" role="tabpanel">
  <div class="tools">
    <div class="tool-card" id="tool-ytdlp">
      <b>yt-dlp</b>
      <div><span id="tool-ytdlp-version"></span><br><span class="muted" id="tool-ytdlp-checked"></span></div>
      <button class="btn" id="btn-update-ytdlp" data-i18n="tools.updateNow"></button>
    </div>
    <div class="tool-card" id="tool-ffmpeg">
      <b>ffmpeg</b>
      <div><span id="tool-ffmpeg-version"></span> <span class="muted" data-i18n="tools.ffprobeIncluded"></span><br><span class="muted" id="btn-update-ffmpeg-note" data-i18n="tools.mediaNote"></span></div>
      <button class="btn" id="btn-update-ffmpeg" data-i18n="tools.update"></button>
    </div>
    <div class="tool-card" id="tool-deno">
      <b>deno</b>
      <div><span id="tool-deno-version"></span> <span class="muted" data-i18n="tools.denoNote"></span></div>
      <span></span>
    </div>
    <p class="note warn-text" id="tools-busy-note" data-i18n="tools.busyNote" hidden></p>
    <p class="note" id="tools-update-result" hidden></p>
    <div class="form">
      <span class="lbl" data-i18n="tools.installPath"></span>
      <div class="field"><code id="tool-install-path"></code></div>
    </div>
    <p class="note" data-i18n="tools.keepOnFail"></p>
  </div>
</section>`;

const TOOLS: ToolId[] = ['ytdlp', 'ffmpeg', 'deno'];

function renderTools(root: HTMLElement, t: Translate, state: AppState, pending: boolean): void {
  const busy = queueBusy(state.queue.summary);
  const disabled = updateDisabled(state.queue.summary, state.tools.phase, pending);
  applyTexts(root, t);
  root.querySelectorAll<HTMLButtonElement>('.tool-card button').forEach((btn) => {
    btn.disabled = disabled;
    btn.title = busy ? t('tools.busyTooltip') : '';
  });
  byId(root, 'tools-busy-note').hidden = !busy;
  TOOLS.forEach((id) => {
    byId(root, `tool-${id}-version`).textContent = state.tools.versions[id] ?? t('tools.notInstalled');
  });
  const at = state.tools.ytdlpCheckedAt ?? state.settings.ytdlpCheckedAt;
  showNote(byId(root, 'tool-ytdlp-checked'), checkedText(t, at, Date.now(), formatFinishedAt));
  showNote(byId(root, 'tools-update-result'), updateResultText(t, state.toolsUpdate));
}

export const mountTools: MountView = (root, ctx) => {
  root.innerHTML = MARKUP;
  const buttons: Record<ToolsTarget, HTMLButtonElement> = {
    ytdlp: byId(root, 'btn-update-ytdlp'),
    media: byId(root, 'btn-update-ffmpeg'),
  };
  let pending = false;
  let last: AppState | null = null;
  const render = (state: AppState) => renderTools(root, ctx.t, state, pending);

  (Object.keys(buttons) as ToolsTarget[]).forEach((target) =>
    buttons[target].addEventListener('click', () => {
      pending = true;
      if (last) render(last);
      ctx.ipc
        .toolsUpdate(target)
        .then((r) => ctx.dispatch({ kind: 'toolsUpdated', result: r }), (e: unknown) => reportCommandError(ctx, e))
        .finally(() => {
          pending = false;
          if (last) render(last);
        });
    }),
  );

  return {
    update(state) {
      last = state;
      byId(root, 'tool-install-path').textContent = state.binDir;
      render(state);
    },
  };
};
