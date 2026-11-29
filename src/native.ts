// 플러그인 래퍼: 클립보드 읽기·알림·폴더 대화상자·URL 열기(docs/design/ipc-and-platform.md ⑤).
import { readText } from '@tauri-apps/plugin-clipboard-manager';
import { open } from '@tauri-apps/plugin-dialog';
import { sendNotification } from '@tauri-apps/plugin-notification';
import { openUrl } from '@tauri-apps/plugin-opener';

/** [붙여넣기]: Rust 측 클립보드 텍스트(WKWebView 확인 말풍선 회피). */
export const readClipboardText = (): Promise<string> => readText();

/** macOS 알림 발송. 권한 상태는 알 수 없다(F8). */
export function sendSystemNotification(title: string, body?: string): void {
  sendNotification(body === undefined ? { title } : { title, body });
}

/** 폴더 선택. 취소면 null. */
export const pickFolder = (defaultPath?: string): Promise<string | null> =>
  open({ directory: true, multiple: false, defaultPath });

/** 기본 브라우저로 열기(릴리스 페이지, 권한 범위는 capabilities). */
export const openExternal = (url: string): Promise<void> => openUrl(url);
