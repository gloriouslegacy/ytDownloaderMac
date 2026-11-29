// 설정 창 진입점(settings.html): 이벤트 구독(버퍼링) → bootstrap → store → 설정 탭 4개·토스트 배선(F2·F8·F9·F10·F11·F12).
// 알림·로그 패널은 메인 창 몫이라 여기서는 item:finished·queue:drained·log:lines 를 store 에만 넘긴다(store 는 무시).
// 구독·bootstrap 이 실패하면 시작 실패 화면 + [다시 시도](공통 예외).
/// <reference types="vite/client" />
import './styles.css';
import { boot } from './boot';
import type { MountView } from './views/ctx';
import { mountAbout } from './views/settings/about';
import { mountDefaults } from './views/settings/defaults';
import { mountGeneral } from './views/settings/general';
import { mountTools } from './views/settings/tools';
import { mountToast } from './views/toast';

const $ = (id: string) => document.getElementById(id)!;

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

boot({
  name: 'settings',
  rootId: 'settings-window',
  mount: (ctx) => {
    const views = [...PANELS.map(([name, mount]) => mount($(`root-${name}`), ctx)), mountToast($('toast-slot'), ctx)];
    bindTabs(PANELS.map(([name]) => $(`stab-${name}`)));
    return { views };
  },
});
