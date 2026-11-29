// 설정 창 진입점(settings.html): 이벤트 구독(버퍼링) → bootstrap → store → 설정 탭 4개·토스트 배선(F2·F8·F9·F10·F11·F12).
// 알림·로그 패널은 메인 창 몫이라 여기서는 item:finished·queue:drained·log:lines 를 store 에만 넘긴다(store 는 무시).
// 구독·bootstrap 이 실패하면 시작 실패 화면 + [다시 시도](공통 예외).
/// <reference types="vite/client" />
import './styles.css';
import * as ipc from './ipc';
import * as native from './native';
import { onMissing, setLanguage, t } from './i18n';
import { initState, reduce, type Action, type AppState } from './store';
import { applyTheme } from './theme';
import type { AppEvent, Language } from './types';
import type { MountView, View, ViewCtx } from './views/ctx';
import { mountAbout } from './views/settings/about';
import { mountDefaults } from './views/settings/defaults';
import { applyTexts, mountGeneral } from './views/settings/general';
import { mountTools } from './views/settings/tools';
import { mountToast } from './views/toast';

const $ = (id: string) => document.getElementById(id)!;

function logError(op: string, e: unknown): void {
  // log_ui 자체의 실패는 다시 log_ui 로 보내지 않는다(무한 반복 방지).
  if (e instanceof ipc.CommandError && e.command === 'logUi') return;
  const detail = e instanceof Error ? (e.stack ?? e.message) : String(e);
  void ipc.logUi('error', `window=settings op=${op} error=${detail}`);
}

onMissing((key, lang) => void ipc.logUi('warn', `window=settings op=i18n missing_key=${key} lang=${lang}`));
window.addEventListener('error', (e) => logError('uncaught', e.error ?? e.message));
window.addEventListener('unhandledrejection', (e) => logError('unhandledRejection', e.reason));

/** 탭 버튼 글자·문서 제목. 패널 문구는 각 view 가 update 마다 다시 넣는다. */
function applyLanguage(lang: Language): void {
  setLanguage(lang);
  document.documentElement.lang = lang;
  applyTexts(document, t);
}

/** 누른 아이콘 탭만 on, data-panel 패널만 보인다. */
function bindTabs(tabs: HTMLElement[]): void {
  const select = (tab: HTMLElement) =>
    tabs.forEach((other) => {
      const on = other === tab;
      other.classList.toggle('on', on);
      other.setAttribute('aria-selected', String(on));
      $(other.dataset.panel ?? '').hidden = !on;
    });
  tabs.forEach((tab) => tab.addEventListener('click', () => select(tab)));
  select(tabs[0]);
}

const PANELS: [string, MountView][] = [
  ['general', mountGeneral],
  ['defaults', mountDefaults],
  ['tools', mountTools],
  ['about', mountAbout],
];

// 시작 실패 화면(공통 예외): 정적 템플릿, 문구는 textContent 로만 넣는다.
const START_FAILED = `
<div id="start-failed" role="alert" style="height:100%;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:12px;padding:24px;text-align:center">
  <p id="start-failed-text"></p>
  <button class="btn primary" id="btn-start-retry"></button>
</div>`;

/** 창 대신 가운데 문구 + [다시 시도]. 누르면 이 화면을 치우고 retry 를 부른다. */
function showStartFailed(retry: () => void): void {
  const win = $('settings-window');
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

/** 화면 배선. 여기부터 끝까지 await 가 없어 그 사이 이벤트는 끼어들지 않는다. 언어 변경은 각 view 의 update 가 다시 넣는다. */
function wire({ state: initial, early, route }: Connected): void {
  let state = early.reduce(reduce, initial);
  applyLanguage(state.settings.language);
  let offTheme = applyTheme(state.settings.theme);

  const ctx: ViewCtx = { t, ipc, native, dispatch };
  const views: View[] = [...PANELS.map(([name, mount]) => mount($(`root-${name}`), ctx)), mountToast($('toast-slot'), ctx)];
  const render = () => views.forEach((view) => view.update(state));

  function dispatch(action: Action): void {
    const prev = state.settings;
    state = reduce(state, action);
    if (state.settings.language !== prev.language) applyLanguage(state.settings.language);
    if (state.settings.theme !== prev.theme) {
      offTheme();
      offTheme = applyTheme(state.settings.theme);
    }
    render();
  }

  bindTabs(PANELS.map(([name]) => $(`stab-${name}`)));
  render();
  route(dispatch);
}

/** 구독·bootstrap 실패만 시작 실패 화면(재시도 가능). 배선 중 오류는 버그라 로그로만 남긴다. */
function start(): void {
  connect()
    .then(wire, (e: unknown) => {
      logError('connect', e);
      showStartFailed(start);
    })
    .catch((e: unknown) => logError('start', e));
}

start();
