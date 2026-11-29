// 이벤트·명령 결과 → 화면 상태(순수 reducer). 상태 진실은 Rust — 낙관적 갱신 없이 Rust 가 보낸 값만 반영한다.
import type { CodeGroup } from './i18n';
import type { CommandName } from './ipc';
import type {
  AppCheckResult,
  AppEvent,
  AppUpdate,
  Bootstrap,
  EnqueueResult,
  ErrorDto,
  FormatInfo,
  HistoryEntry,
  ItemId,
  QueueProgress,
  QueueSnapshot,
  Settings,
  ToolsState,
  ToolsUpdateResult,
} from './types';

/** 창 하단 토스트(F7·F9 저장 실패, 4초 — 타이머는 view). */
export type ToastKind = 'historySaveFailed' | 'settingsSaveFailed';

export interface AppState {
  settings: Settings;
  formats: FormatInfo[];
  appVersion: string;
  /** 도구 설치 경로(설정 도구 탭). */
  binDir: string;
  tools: ToolsState;
  queue: QueueSnapshot;
  /** 진행 중 항목별 최신 진행(F6). 진행이 아닌 항목은 queue:changed 때 지운다. */
  progress: Partial<Record<ItemId, QueueProgress>>;
  /** 최신이 앞(F7). */
  history: HistoryEntry[];
  /** [파인더에서 보기] 가 NotFound 였던 기록 id("파일을 찾을 수 없음", F7). */
  missingHistory: string[];
  /** 도구 배너는 tools.phase 로 그린다. folder = 쓸 수 없는 저장 폴더 경로(F3), update = 새 버전(F12). */
  banners: { update: AppUpdate | null; folder: string | null };
  /** 마지막 [큐에 추가] 경고 개수(F3). 모두 0 이면 null. */
  urlWarning: { invalid: number; duplicate: number; unprocessed: number } | null;
  /** 설정 저장 거부(F9 입력칸 문구). key 는 JSON 키(`maxN`·`subtitles.lang`·`saveDir`). */
  settingsError: { key: string; code: string } | null;
  /** 설정 도구 탭 마지막 수동 업데이트 결과(F2). */
  toolsUpdate: { result: ToolsUpdateResult['result'] } | { error: ErrorDto } | null;
  /** 설정 정보 탭 [업데이트 확인] 결과(F12). */
  updateCheck: AppCheckResult['result'] | 'failed' | null;
  toast: ToastKind | null;
  /** 문구 코드(`<group>.<code>`)로 그리는 토스트 — 메인 창 옵션 행의 설정 거부(F9). */
  toastError: { group: CodeGroup; error: ErrorDto } | null;
  /** 진행 중 창 닫기·⌘Q(F13 모달). */
  closeRequested: boolean;
  /** 위 칸에 대응하지 않는 명령 실패(감추지 않고 보관). */
  lastError: { command: CommandName; error: ErrorDto } | null;
}

export type Action =
  | AppEvent
  | { kind: 'settingsSaved'; settings: Settings }
  | { kind: 'enqueued'; result: EnqueueResult }
  | { kind: 'historyRemoved'; id: string }
  | { kind: 'historyCleared' }
  | { kind: 'toolsUpdated'; result: ToolsUpdateResult }
  | { kind: 'updateChecked'; result: AppCheckResult }
  /** target = 대상 기록 id(historyReveal). */
  | { kind: 'commandFailed'; command: CommandName; error: ErrorDto; target?: string }
  | { kind: 'toastError'; group: CodeGroup; error: ErrorDto }
  | { kind: 'toastDismissed' }
  | { kind: 'closeDismissed' };

export function initState(b: Bootstrap): AppState {
  return {
    settings: b.settings,
    formats: b.formats,
    appVersion: b.appVersion,
    binDir: b.binDir,
    tools: b.tools,
    queue: b.queue,
    progress: {},
    history: b.history,
    missingHistory: [],
    banners: { update: null, folder: null },
    urlWarning: null,
    settingsError: null,
    toolsUpdate: null,
    updateCheck: null,
    toast: null,
    toastError: null,
    closeRequested: false,
    lastError: null,
  };
}

/** 진행 중이 아닌 항목의 진행 값은 버린다. */
function keepRunningProgress(progress: AppState['progress'], queue: QueueSnapshot): AppState['progress'] {
  const next: AppState['progress'] = {};
  for (const item of queue.items) {
    const p = progress[item.id];
    if (item.state === 'running' && p) next[item.id] = p;
  }
  return next;
}

/** log:lines(logbuf)·item:finished·queue:drained(notify)는 화면 상태를 바꾸지 않는다. */
function reduceEvent(state: AppState, e: AppEvent): AppState {
  switch (e.kind) {
    case 'toolsState':
      return { ...state, tools: e.payload };
    case 'queueChanged':
      return { ...state, queue: e.payload, progress: keepRunningProgress(state.progress, e.payload) };
    case 'queueProgress':
      return { ...state, progress: { ...state.progress, [e.payload.id]: e.payload } };
    case 'settingsChanged':
      return { ...state, settings: e.payload, banners: { ...state.banners, folder: null } };
    case 'historyChanged': {
      const { entries, saveFailed } = e.payload;
      const missingHistory = state.missingHistory.filter((id) => entries.some((h) => h.id === id));
      return { ...state, history: entries, missingHistory, toast: saveFailed ? 'historySaveFailed' : state.toast };
    }
    case 'appUpdate':
      return { ...state, banners: { ...state.banners, update: e.payload } };
    case 'closeRequested':
      return { ...state, closeRequested: e.payload.running };
    case 'logLines':
    case 'itemFinished':
    case 'queueDrained':
      return state;
  }
}

function enqueued(state: AppState, r: EnqueueResult): AppState {
  const warn = { invalid: r.invalidCount, duplicate: r.duplicateCount, unprocessed: r.unprocessedCount };
  const any = warn.invalid + warn.duplicate + warn.unprocessed > 0;
  return { ...state, urlWarning: any ? warn : null, banners: { ...state.banners, folder: null } };
}

function commandFailed(state: AppState, a: Extract<Action, { kind: 'commandFailed' }>): AppState {
  const { command, error } = a;
  switch (command) {
    case 'queueAdd':
    case 'historyRequeue':
      if (error.code === 'NotWritable') return { ...state, banners: { ...state.banners, folder: error.detail ?? '' } };
      break;
    case 'settingsUpdate':
      if (error.code === 'SaveFailed') return { ...state, toast: 'settingsSaveFailed' };
      return { ...state, settingsError: { key: error.detail ?? '', code: error.code } };
    case 'historyRemove':
    case 'historyClear':
      if (error.code === 'SaveFailed') return { ...state, toast: 'historySaveFailed' };
      break;
    case 'historyReveal':
      if (error.code === 'NotFound' && a.target !== undefined && !state.missingHistory.includes(a.target)) {
        return { ...state, missingHistory: [...state.missingHistory, a.target] };
      }
      break;
    case 'toolsUpdate':
      return { ...state, toolsUpdate: { error } };
    case 'appCheckUpdate':
      return { ...state, updateCheck: 'failed' };
  }
  return { ...state, lastError: { command, error } };
}

export function reduce(state: AppState, a: Action): AppState {
  switch (a.kind) {
    case 'settingsSaved':
      return { ...state, settings: a.settings, settingsError: null, banners: { ...state.banners, folder: null } };
    case 'enqueued':
      return enqueued(state, a.result);
    case 'historyRemoved':
      return { ...state, history: state.history.filter((h) => h.id !== a.id) };
    case 'historyCleared':
      return { ...state, history: [], missingHistory: [] };
    case 'toolsUpdated':
      return { ...state, toolsUpdate: { result: a.result.result } };
    case 'updateChecked': {
      const r = a.result;
      const update = r.result === 'newer' ? { version: r.version, url: r.url } : state.banners.update;
      return { ...state, updateCheck: r.result, banners: { ...state.banners, update } };
    }
    case 'commandFailed':
      return commandFailed(state, a);
    case 'toastError':
      return { ...state, toastError: { group: a.group, error: a.error } };
    case 'toastDismissed':
      return { ...state, toast: null, toastError: null };
    case 'closeDismissed':
      return { ...state, closeRequested: false };
    default:
      return reduceEvent(state, a);
  }
}
