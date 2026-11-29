// 설정 창 정보 탭(F12·F14): 앱 버전(bootstrap 값)·[업데이트 확인]과 결과·GitHub 링크·서명 안 된 앱 안내.
import type { AppState } from '../../store';
import type { MountView, Translate } from '../ctx';
import { applyTexts, reportCommandError } from '../dom';
import { byId, showNote } from './general';

const REPO_URL = 'https://github.com/gloriouslegacy/ytDownloaderMac';

/** 수동 확인 결과 문구(F12). 새 버전 번호는 확인 결과가 넣은 배너 값에서 읽는다. */
export function checkResultText(t: Translate, check: AppState['updateCheck'], update: AppState['banners']['update']): string {
  switch (check) {
    case 'newer':
      return t('about.newer', { version: update?.version ?? '' });
    case 'latest':
      return t('common.latest');
    case 'failed':
      return t('about.checkFailed');
    case null:
      return '';
  }
}

const MARKUP = `
<section class="set-panel about" id="spanel-about" role="tabpanel">
  <div class="app-icon"><svg viewBox="0 0 24 24"><path d="M12 4v11M7 10l5 5 5-5M5 20h14"/></svg></div>
  <h2 data-i18n="app.title"></h2>
  <p class="muted" id="about-version"></p>
  <p><button class="btn" id="btn-check-update" data-i18n="about.checkUpdate"></button></p>
  <p class="muted" id="check-update-result" hidden></p>
  <p><a href="${REPO_URL}" id="about-github">${REPO_URL.replace('https://', '')}</a></p>
  <p class="note" id="about-unsigned-note" data-i18n="about.unsignedNote"></p>
</section>`;

export const mountAbout: MountView = (root, ctx) => {
  root.innerHTML = MARKUP;
  const version = byId(root, 'about-version');
  const check = byId<HTMLButtonElement>(root, 'btn-check-update');
  const result = byId(root, 'check-update-result');

  check.addEventListener('click', () => {
    check.disabled = true;
    ctx.ipc
      .appCheckUpdate(true)
      .then((r) => ctx.dispatch({ kind: 'updateChecked', result: r }), (e: unknown) => reportCommandError(ctx, e))
      .finally(() => {
        check.disabled = false;
      });
  });
  byId(root, 'about-github').addEventListener('click', (e) => {
    e.preventDefault();
    ctx.native
      .openExternal(REPO_URL)
      .catch((err: unknown) => ctx.ipc.logUi('error', `view=settings.about op=openExternal error=${String(err)}`));
  });

  return {
    update(state) {
      applyTexts(root, ctx.t);
      version.textContent = ctx.t('about.version', { version: state.appVersion });
      showNote(result, checkResultText(ctx.t, state.updateCheck, state.banners.update));
    },
  };
};
