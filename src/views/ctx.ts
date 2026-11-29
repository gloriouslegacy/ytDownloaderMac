// 화면 조각(views/*) 공용 계약. 메인이 정한 형태 — 각 view 는 MountView 를 export 한다.
// view 는 상태를 직접 바꾸지 않는다: 명령은 ctx.ipc, 결과·실패는 ctx.dispatch 로 store 에 넘긴다.
import type { Action, AppState } from '../store';

export type Translate = (key: string, params?: Record<string, string | number>) => string;

export interface ViewCtx {
  t: Translate;
  ipc: typeof import('../ipc');
  native: typeof import('../native');
  dispatch: (action: Action) => void;
}

export interface View {
  update(state: AppState): void;
}

export type MountView = (root: HTMLElement, ctx: ViewCtx) => View;
