// F6 진행 표시·F7 완료 시각 표기. 값은 Rust(queue:progress)가 준 그대로, 여기서는 표기만 바꾼다.
import { getLanguage, t } from './i18n';

/** `3.10MiB/s` → `3.1MB/s`: 값은 그대로 소수 1자리, 단위만 KiB→KB·MiB→MB·GiB→GB. 형식 밖이면 원문. */
export function formatSpeed(raw: string): string {
  const m = /^\s*(\d+(?:\.\d+)?)\s*([KMG]?)i?B\/s\s*$/.exec(raw);
  return m ? `${Number(m[1]).toFixed(1)}${m[2]}B/s` : raw;
}

/** 남은 초 → 1시간 미만 `m:ss`, 이상 `h:mm:ss`. 없으면(Unknown) undefined. */
export function formatEta(seconds?: number): string | undefined {
  if (seconds === undefined) return undefined;
  const pad = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = Math.floor(seconds % 60);
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

export type ProgressValues = { percent?: number; speed?: string; eta?: number };

/** `42% · 3.1MB/s · 남은 0:37` — 없는 값은 그 부분을 뺀다. 퍼센트는 내림(끝나기 전 100% 방지). */
export function progressText(p: ProgressValues): string {
  const eta = formatEta(p.eta);
  return [
    p.percent === undefined ? undefined : `${Math.floor(p.percent)}%`,
    p.speed === undefined ? undefined : formatSpeed(p.speed),
    eta === undefined ? undefined : t('progress.eta', { eta }),
  ]
    .filter((part) => part !== undefined)
    .join(' · ');
}

/** 재생목록·채널 위치 `2/5`. 둘 중 하나라도 없으면 undefined. */
export function playlistPosition(index?: number, count?: number): string | undefined {
  return index === undefined || count === undefined ? undefined : `${index}/${count}`;
}

/** 완료 시각(Unix ms)을 현재 언어의 로컬 날짜·시각으로. */
export function formatFinishedAt(unixMillis: number): string {
  const locale = getLanguage() === 'ko' ? 'ko-KR' : 'en-US';
  return new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' }).format(unixMillis);
}
