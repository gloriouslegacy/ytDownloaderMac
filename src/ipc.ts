// invoke·listen 래퍼. 명령·이벤트 와이어 이름은 이 파일에만 둔다(docs/design/ipc-and-platform.md 표).
import { invoke, type InvokeArgs } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AppCheckResult,
  AppEvent,
  Bootstrap,
  EnqueueResult,
  ErrorDto,
  EventKind,
  Format,
  ItemId,
  LogLevel,
  Settings,
  SettingsPatch,
  ToolsTarget,
  ToolsUpdateResult,
} from './types';

const COMMANDS = {
  bootstrap: 'bootstrap',
  settingsUpdate: 'settings_update',
  toolsInstall: 'tools_install',
  toolsUpdate: 'tools_update',
  queueAdd: 'queue_add',
  queueSkip: 'queue_skip',
  queueRetry: 'queue_retry',
  queueRemove: 'queue_remove',
  queueStopAll: 'queue_stop_all',
  queueResume: 'queue_resume',
  queueClearDone: 'queue_clear_done',
  historyRemove: 'history_remove',
  historyClear: 'history_clear',
  historyRequeue: 'history_requeue',
  historyReveal: 'history_reveal',
  appCheckUpdate: 'app_check_update',
  appQuit: 'app_quit',
  openSettings: 'open_settings',
  logUi: 'log_ui',
} as const;
export type CommandName = keyof typeof COMMANDS;

const EVENTS: Record<EventKind, string> = {
  toolsState: 'tools:state',
  queueChanged: 'queue:changed',
  queueProgress: 'queue:progress',
  logLines: 'log:lines',
  itemFinished: 'item:finished',
  queueDrained: 'queue:drained',
  settingsChanged: 'settings:changed',
  historyChanged: 'history:changed',
  appUpdate: 'app:update',
  closeRequested: 'app:close-requested',
};

/** 명령 실패. Rust 의 `{code, detail?}` 를 그대로 싣는다(문구 번역은 i18n). */
export class CommandError extends Error {
  readonly code: string;
  readonly detail?: string;

  constructor(
    readonly command: CommandName,
    dto: ErrorDto,
    options?: ErrorOptions,
  ) {
    super(`command=${command} code=${dto.code}`, options);
    this.name = 'CommandError';
    this.code = dto.code;
    this.detail = dto.detail;
  }
}

/** Rust 오류는 ErrorDto, 그 밖(인자 역직렬화 실패 등 Tauri 문자열 오류)은 `Unknown`. */
function toErrorDto(e: unknown): ErrorDto {
  if (typeof e === 'object' && e !== null && typeof (e as ErrorDto).code === 'string') {
    const { code, detail } = e as ErrorDto;
    return typeof detail === 'string' ? { code, detail } : { code };
  }
  return { code: 'Unknown', detail: String(e) };
}

async function call<T>(command: CommandName, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(COMMANDS[command], args);
  } catch (e) {
    throw new CommandError(command, toErrorDto(e), { cause: e });
  }
}

export const bootstrap = () => call<Bootstrap>('bootstrap');
export const settingsUpdate = (patch: SettingsPatch) => call<Settings>('settingsUpdate', { patch });
export const toolsInstall = () => call<void>('toolsInstall');
export const toolsUpdate = (target: ToolsTarget) => call<ToolsUpdateResult>('toolsUpdate', { target });
export const queueAdd = (text: string, format: Format) => call<EnqueueResult>('queueAdd', { text, format });
export const queueSkip = (id: ItemId) => call<void>('queueSkip', { id });
export const queueRetry = (id: ItemId) => call<void>('queueRetry', { id });
export const queueRemove = (id: ItemId) => call<void>('queueRemove', { id });
export const queueStopAll = () => call<void>('queueStopAll');
export const queueResume = () => call<void>('queueResume');
export const queueClearDone = () => call<void>('queueClearDone');
export const historyRemove = (id: string) => call<void>('historyRemove', { id });
export const historyClear = () => call<void>('historyClear');
export const historyRequeue = (id: string) => call<EnqueueResult>('historyRequeue', { id });
export const historyReveal = (id: string) => call<void>('historyReveal', { id });
export const appCheckUpdate = (manual: boolean) => call<AppCheckResult>('appCheckUpdate', { manual });
export const appQuit = () => call<void>('appQuit');
export const openSettings = () => call<void>('openSettings');
export const logUi = (level: LogLevel, message: string) => call<void>('logUi', { level, message });

/** 모든 Rust 이벤트를 `{kind, payload}` 로 받는다. 반환 함수로 전부 해제. 일부 구독이 실패하면 나머지를 풀고 던진다. */
export async function listenAll(handler: (event: AppEvent) => void): Promise<() => void> {
  const kinds = Object.keys(EVENTS) as EventKind[];
  const results = await Promise.allSettled(
    kinds.map((kind) => listen(EVENTS[kind], (e) => handler({ kind, payload: e.payload } as AppEvent))),
  );
  const offs = results.flatMap((r) => (r.status === 'fulfilled' ? [r.value] : []));
  const failed = results.find((r): r is PromiseRejectedResult => r.status === 'rejected');
  if (failed) {
    offs.forEach((off) => off());
    throw new Error(`event subscribe failed: subscribed=${offs.length} total=${kinds.length}`, {
      cause: failed.reason,
    });
  }
  return () => offs.forEach((off) => off());
}
