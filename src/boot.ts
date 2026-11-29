// 두 창 공통 시작 순서: 이벤트 구독(버퍼링) → bootstrap → 버퍼 재생 → 언어·테마 → mount → render.
// 구독·bootstrap 이 실패하면 시작 실패 화면 + [다시 시도](공통 예외). 오류·누락 키는 log_ui 로 남긴다.
// 창마다 다른 부분(창 이름·루트 요소·추가 문구·mount 할 view·store 밖 처리)은 WindowSpec 으로 받는다.
import * as ipc from './ipc';
import * as native from './native';
import { onMissing, setLanguage, t } from './i18n';
import { initState, reduce, type Action, type AppState } from './store';
import { applyTheme } from './theme';
import type { AppEvent, Language } from './types';
import type { View, ViewCtx } from './views/ctx';
import { applyTexts } from './views/settings/general';

const $ = (id: string) => document.getElementById(id)!;

type LogError = (op: string, e: unknown) => void;

export interface WindowSpec {
  /** log_ui 의 window= 값 */
  name: string;
  /** 시작 실패 때 숨길 창 루트 요소 id */
  rootId: string;
  /** 공통 문구 적용 뒤 창별 문구(언어가 바뀔 때마다) */
  onLanguage?: () => void;
  /** view mount·탭 등 창별 배선. onEvent 는 store 밖 처리(버퍼 재생 포함) */
  mount: (ctx: ViewCtx, win: { state: () => AppState; logError: LogError }) => { views: View[]; onEvent?: (e: AppEvent) => void };
}

// 시작 실패 화면(공통 예외): 정적 템플릿, 문구는 textContent 로만 넣는다.
const START_FAILED = `
<div id="start-failed" role="alert" style="height:100%;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:12px;padding:24px;text-align:center">
  <p id="start-failed-text"></p>
  <button class="btn primary" id="btn-start-retry"></button>
</div>`;

/** 창 대신 가운데 문구 + [다시 시도]. 누르면 이 화면을 치우고 retry 를 부른다. */
function showStartFailed(rootId: string, retry: () => void): void {
  const win = $(rootId);
  const tpl = document.createElement('template');
  tpl.innerHTML = START_FAILED.trim();
  const screen = tpl.content.firstElementChild as HTMLElement;
  screen.querySelector('p')!.textContent = t('app.startFailed');
  const button = screen.querySelector('button')!;
  button.textContent = t('app.retry');
  button.addEventListener('click', () => {
    screen.remove();
    win.hidden = false;
    retry();
  });
  win.hidden = true;
  document.body.append(screen);
}

interface Connected {
  state: AppState;
  early: AppEvent[];
  route: (handler: (e: AppEvent) => void) => void;
}

/** 이벤트 구독(버퍼링) → bootstrap. bootstrap 이 실패하면 구독을 풀고 던진다(재시도 때 중복 구독 방지). */
async function connect(): Promise<Connected> {
  const early: AppEvent[] = [];
  let onEvent: (e: AppEvent) => void = (e) => early.push(e);
  const off = await ipc.listenAll((e) => onEvent(e));
  try {
    return { state: initState(await ipc.bootstrap()), early, route: (handler) => (onEvent = handler) };
  } catch (e) {
    off();
    throw e;
  }
}

function applyLanguage(spec: WindowSpec, lang: Language): void {
  setLanguage(lang);
  document.documentElement.lang = lang;
  applyTexts(document, t);
  spec.onLanguage?.();
}

/** 화면 배선. 여기부터 끝까지 await 가 없어 그 사이 이벤트는 끼어들지 않는다. 언어 변경은 각 view 의 update 가 다시 넣는다. */
function wire(spec: WindowSpec, logError: LogError, { state: initial, early, route }: Connected): void {
  let state = early.reduce(reduce, initial);
  applyLanguage(spec, state.settings.language);
  let offTheme = applyTheme(state.settings.theme);

  const ctx: ViewCtx = { t, ipc, native, dispatch };
  const { views, onEvent } = spec.mount(ctx, { state: () => state, logError });
  const render = () => views.forEach((view) => view.update(state));

  function dispatch(action: Action): void {
    const prev = state.settings;
    state = reduce(state, action);
    if (state.settings.language !== prev.language) applyLanguage(spec, state.settings.language);
    if (state.settings.theme !== prev.theme) {
      offTheme();
      offTheme = applyTheme(state.settings.theme);
    }
    render();
  }

  render();
  if (onEvent) early.forEach(onEvent);
  route((e) => {
    dispatch(e);
    onEvent?.(e);
  });
}

/** 오류 기록 등록 후 시작한다. 구독·bootstrap 실패만 시작 실패 화면(재시도 가능), 배선 중 오류는 버그라 로그로만 남긴다. */
export function boot(spec: WindowSpec): void {
  const logError: LogError = (op, e) => {
    // log_ui 자체의 실패는 다시 log_ui 로 보내지 않는다(무한 반복 방지).
    if (e instanceof ipc.CommandError && e.command === 'logUi') return;
    const detail = e instanceof Error ? (e.stack ?? e.message) : String(e);
    void ipc.logUi('error', `window=${spec.name} op=${op} error=${detail}`);
  };
  onMissing((key, lang) => void ipc.logUi('warn', `window=${spec.name} op=i18n missing_key=${key} lang=${lang}`));
  window.addEventListener('error', (e) => logError('uncaught', e.error ?? e.message));
  window.addEventListener('unhandledrejection', (e) => logError('unhandledRejection', e.reason));

  const start = (): void => {
    connect()
      .then((c) => wire(spec, logError, c), (e: unknown) => {
        logError('connect', e);
        showStartFailed(spec.rootId, start);
      })
      .catch((e: unknown) => logError('start', e));
  };
  start();
}
