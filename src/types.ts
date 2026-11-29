// Rust DTO 미러(crates/core/src/dto.rs·settings.rs·history.rs·format.rs·options.rs 의 serde 모양).
// 명령 반환은 docs/design/ipc-and-platform.md 명령 표. Rust 쪽을 바꾸면 같은 발주에서 이 파일도 바꾼다.

export type UnixMillis = number;
/** 큐 항목 ID(세션 내 증가). */
export type ItemId = number;

export type ToolId = 'ytdlp' | 'ffmpeg' | 'ffprobe' | 'deno';
export type Format = 'best' | 'p1080' | 'p720' | 'p480' | 'mp3' | 'audioOriginal' | 'flac';
export type FormatKind = 'video' | 'audio';
export interface FormatInfo {
  id: Format;
  kind: FormatKind;
}

export type Language = 'ko' | 'en';
export type Theme = 'system' | 'light' | 'dark';
export type SubtitleFormat = 'srt' | 'vtt';
export interface SubtitleOptions {
  enabled: boolean;
  /** 영문자·하이픈 2~10자. */
  lang: string;
  format: SubtitleFormat;
}

/** settings.json 본문·`settings:changed` 페이로드(F9). */
export interface Settings {
  saveDir: string;
  defaultFormat: Format;
  subtitles: SubtitleOptions;
  thumbnail: boolean;
  structured: boolean;
  /** 1~999. */
  maxN: number;
  singleOnly: boolean;
  language: Language;
  theme: Theme;
  notify: boolean;
  /** null = 확인한 적 없음(Rust Option, 직렬화 생략 없음). */
  ytdlpCheckedAt: UnixMillis | null;
}
export type SettingsPatch = Partial<Settings>;

/** 기록 탭 한 행(F7). */
export interface HistoryEntry {
  id: string;
  title: string;
  url: string;
  format: Format;
  finishedAt: UnixMillis;
  ok: boolean;
  /** 재생목록·채널이면 파일들이 저장된 폴더. */
  path: string;
}

/** 항목 실패 사유 코드(F4 ①~⑤ + 도구 없음·일부 실패). 문구는 i18n. */
export type FailureReason =
  | { code: 'Unavailable'; raw: string }
  | { code: 'LoginRequired' }
  | { code: 'NoSpace' }
  | { code: 'Postprocess' }
  | { code: 'ToolMissing' }
  | { code: 'Partial'; failed: number; total: number }
  | { code: 'Raw'; text: string };
export type FailureCode = FailureReason['code'];

export type ItemState =
  | { state: 'waiting' }
  | { state: 'running' }
  | { state: 'done'; alreadyExists: boolean }
  | { state: 'failed'; reason: FailureReason }
  | { state: 'skipped' };

/** `queue:changed` 항목 행. 상태 필드는 평평하게 펼쳐진다(serde flatten). */
export type QueueItem = {
  id: ItemId;
  url: string;
  /** 메타 정보 전에는 URL, 받은 뒤엔 제목. */
  title: string;
  format: Format;
} & ItemState;

export interface QueueSummary {
  waiting: number;
  running: number;
  failed: number;
}
export interface QueueSnapshot {
  items: QueueItem[];
  paused: boolean;
  summary: QueueSummary;
}

export type Stage = 'downloading' | 'converting';
/** `queue:progress`. speed 는 yt-dlp 원문(`3.10MiB/s`), eta 는 남은 초 — 표기 변환은 format.ts. */
export interface QueueProgress {
  id: ItemId;
  percent?: number;
  speed?: string;
  eta?: number;
  index?: number;
  count?: number;
  stage: Stage;
}

/** 명령·도구 오류 `{code, detail?}`. code 는 i18n 키로 번역. */
export interface ErrorDto {
  code: string;
  detail?: string;
}

export type ToolsPhase = 'missing' | 'installing' | 'ready' | 'updating' | 'failed';
/** `tools:state`. */
export interface ToolsState {
  phase: ToolsPhase;
  progress: Partial<Record<ToolId, number>>;
  error?: ErrorDto;
  versions: Partial<Record<ToolId, string>>;
  ytdlpCheckedAt?: UnixMillis;
}

export interface LogLines {
  id: ItemId;
  lines: string[];
}
/** `item:finished`(F8 알림). */
export interface ItemFinished {
  id: ItemId;
  title: string;
  ok: boolean;
  reason?: FailureReason;
}
/** `queue:drained`(F8 알림). */
export interface QueueDrained {
  done: number;
  failed: number;
}
/** `history:changed`(F7): 추가·삭제·전체 삭제 뒤 목록(최신이 앞). 저장 실패여도 목록은 싣는다. */
export interface HistoryChanged {
  entries: HistoryEntry[];
  saveFailed: boolean;
}
export interface AppUpdate {
  version: string;
  url: string;
}
export interface CloseRequested {
  running: boolean;
}

/** `bootstrap` 반환. history 는 최신이 앞. */
export interface Bootstrap {
  settings: Settings;
  formats: FormatInfo[];
  tools: ToolsState;
  queue: QueueSnapshot;
  history: HistoryEntry[];
  appVersion: string;
  /** 도구 설치 폴더(앱 데이터 bin/, 설정 도구 탭 표시). */
  binDir: string;
}

/** `queue_add`·`history_requeue` 반환(F3). 입력창에는 remainingText 만 남긴다. */
export interface EnqueueResult {
  added: ItemId[];
  remainingText: string;
  invalidCount: number;
  duplicateCount: number;
  unprocessedCount: number;
}

export type ToolsTarget = 'ytdlp' | 'media';
export interface ToolsUpdateResult {
  result: 'updated' | 'latest';
  versions: Partial<Record<ToolId, string>>;
}
export type AppCheckResult = { result: 'newer'; version: string; url: string } | { result: 'latest' };

export type LogLevel = 'error' | 'warn' | 'info' | 'debug';

/** 이벤트 종류 → 페이로드. 와이어 이름은 ipc.ts 에만 있다. */
export interface EventPayloads {
  toolsState: ToolsState;
  queueChanged: QueueSnapshot;
  queueProgress: QueueProgress;
  logLines: LogLines;
  itemFinished: ItemFinished;
  queueDrained: QueueDrained;
  settingsChanged: Settings;
  historyChanged: HistoryChanged;
  appUpdate: AppUpdate;
  closeRequested: CloseRequested;
}
export type EventKind = keyof EventPayloads;
export type AppEvent = { [K in EventKind]: { kind: K; payload: EventPayloads[K] } }[EventKind];
