// 메인 창 진입점(index.html): 이벤트 구독(버퍼링) → bootstrap → store → 화면 조각 배선(F3·F4·F6·F7·F8·F10·F11·F12·F13).
// dispatch = reduce → 언어·테마가 바뀌었으면 다시 적용 → 모든 view update. log:lines·알림은 store 밖에서 처리한다.
// 구독·bootstrap 이 실패하면 시작 실패 화면 + [다시 시도](공통 예외).
/// <reference types="vite/client" />
import './styles.css';
import { boot } from './boot';
import * as ipc from './ipc';
import * as native from './native';
import { t } from './i18n';
import { createNotifier } from './notify';
import type { AppEvent } from './types';
import { mountBanners } from './views/banners';
import { mountHistory } from './views/history';
import { mountInput } from './views/input';
import { mountLog, type LogView } from './views/log';
import { mountQueue } from './views/queue';
import { mountQuitModal } from './views/quit-modal';
import { mountToast } from './views/toast';

const $ = (id: string) => document.getElementById(id)!;

/** 큐·기록 탭(.tab)·설정 아이콘 탭(.itab) 공통: 누른 탭만 on, data-panel 패널만 보인다. */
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

/** store 밖 처리: log:lines → 로그 패널, 항목 완료·큐 비움 → 알림(F8). */
function sideEffects(log: LogView, enabled: () => boolean): (e: AppEvent) => void {
  const notify = createNotifier({ send: (text) => native.sendSystemNotification(text), t, enabled });
  return (e) => {
    if (e.kind === 'logLines') log.append(e.payload.lines);
    if (e.kind === 'itemFinished') {
      const { id, title, ok } = e.payload;
      notify({ kind: 'item:finished', payload: { id: String(id), title, ok } });
    }
    if (e.kind === 'queueDrained') notify({ kind: 'queue:drained', payload: e.payload });
  };
}

boot({
  name: 'main',
  rootId: 'main-window',
  onLanguage: () => ($('link-settings').title = t('main.settingsTooltip')),
  mount: (ctx, { state, logError }) => {
    const log = mountLog($('main-window'), ctx);
    const views = [
      mountBanners($('banner-slot'), ctx),
      mountHistory($('panel-history'), ctx),
      mountQuitModal($('modal-slot'), ctx),
      mountToast($('toast-slot'), ctx),
      mountInput($('input-slot'), ctx),
      mountQueue($('queue-slot'), ctx),
      log,
    ];
    bindTabs([$('tab-queue'), $('tab-history')]);
    $('link-settings').addEventListener('click', () => void ipc.openSettings().catch((e: unknown) => logError('openSettings', e)));
    return { views, onEvent: sideEffects(log, () => state().settings.notify) };
  },
});
