//! 큐 상태 머신 `Queue::apply(input) -> Vec<Effect>`(F4). 프로세스·시계·로그 없음 — engine
//! queue_runner 가 효과를 실행한다(docs/design/baseline.md "큐 = 순수 상태 머신 + 액터").
//! 규칙: 동시 진행 최대 1, 중지 상태에선 자동 시작 안 함, 재시도는 같은 고정 옵션으로 큐 끝.
//! 지금 상태에 맞지 않는 입력(이미 끝난 항목 건너뛰기 등 UI·프로세스 경쟁)은 효과 없이 무시한다.

use crate::dto::{
    Event, FailureReason, ItemFinished, ItemId, ItemState, QueueDrained, QueueItem, QueueSnapshot,
    QueueSummary,
};
use crate::format::Format;
use crate::options::ItemOptions;

/// 큐에 넣을 항목이자 [`Effect::Start`] 로 실행할 일. ID 는 호출자가 정한다(세션 내 증가).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSpec {
    pub id: ItemId,
    pub url: String,
    pub format: Format,
    /// [큐에 추가] 시점에 고정된 옵션(F3). 재시도도 이 값 그대로.
    pub options: ItemOptions,
}

/// yt-dlp 프로세스 종료 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exit {
    /// 종료 코드 0. `already_exists` = 같은 경로에 이미 있어 받지 않음(F5).
    Done { already_exists: bool },
    /// 그 밖. `ToolMissing` 이면 큐도 중지 상태가 된다(F4 예외).
    Failed(FailureReason),
}

/// 상태 머신 입력: UI 명령(engine queue 명령)과 프로세스 이벤트.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// 큐 끝에 대기로 추가(F3). 중지 상태면 시작하지 않는다.
    Add(Vec<ItemSpec>),
    /// 진행 중 항목의 프로세스가 끝남.
    Exited { id: ItemId, exit: Exit },
    /// 메타 정보로 받은 영상·재생목록 제목(F4).
    Title { id: ItemId, title: String },
    /// 진행 중 항목 건너뛰기.
    Skip(ItemId),
    /// 실패·건너뜀 항목을 큐 끝에 다시 대기.
    Retry(ItemId),
    /// 대기 항목 삭제.
    Remove(ItemId),
    /// 진행 중 항목 건너뜀 + 자동 시작 멈춤.
    StopAll,
    /// 자동 시작 다시 켬.
    Resume,
    /// 완료 항목 지우기.
    ClearDone,
}

/// 상태 머신 효과. engine 이 순서대로 실행한다.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// 이 항목의 yt-dlp 를 띄운다.
    Start(ItemSpec),
    /// 이 항목의 프로세스 그룹 종료를 요청한다. 끝나면 [`Input::Exited`] 로 알린다.
    Kill(ItemId),
    /// `queue:changed`·`item:finished`·`queue:drained` 이벤트 발행.
    Emit(Event),
}

#[derive(Debug)]
struct Entry {
    spec: ItemSpec,
    title: String,
    state: ItemState,
    /// 건너뛰기·전체 중지로 종료를 요청함 → 종료 결과와 무관하게 건너뜀.
    skip: bool,
    /// 끝난 실행 구간 번호(`queue:drained` 집계용).
    run: u32,
}

#[derive(Debug, Default)]
pub struct Queue {
    entries: Vec<Entry>,
    paused: bool,
    /// 현재 실행 구간 번호. 큐가 빌 때마다(`queue:drained` 생략 포함) 1 증가.
    run: u32,
    /// 이번 구간에 끝난 완료·실패 수. 항목 목록과 따로 세어 ClearDone 이 집계를 줄이지 않는다.
    run_done: u32,
    run_failed: u32,
}

impl Queue {
    pub fn new() -> Self {
        Self::default()
    }

    /// 입력 하나를 반영하고 실행할 효과를 돌려준다. 상태가 바뀌면 끝에 `queue:changed`.
    pub fn apply(&mut self, input: Input) -> Vec<Effect> {
        let was_idle = self.is_idle();
        let mut fx = Vec::new();
        let changed = match input {
            Input::Add(items) => {
                let added = !items.is_empty();
                self.entries.extend(items.into_iter().map(|spec| Entry {
                    title: spec.url.clone(),
                    spec,
                    state: ItemState::Waiting,
                    skip: false,
                    run: 0,
                }));
                added
            }
            Input::Exited { id, exit } => self.exited(id, exit, &mut fx),
            Input::Title { id, title } => self
                .entries
                .iter_mut()
                .find(|e| e.spec.id == id)
                .map(|e| e.title = title)
                .is_some(),
            Input::Skip(id) => {
                self.skip(id, &mut fx);
                false
            }
            Input::Retry(id) => self.retry(id),
            Input::Remove(id) => self
                .position(id, |s| *s == ItemState::Waiting)
                .map(|i| self.entries.remove(i))
                .is_some(),
            Input::StopAll => self.stop_all(&mut fx),
            Input::Resume => std::mem::replace(&mut self.paused, false),
            Input::ClearDone => {
                let before = self.entries.len();
                self.entries
                    .retain(|e| !matches!(e.state, ItemState::Done { .. }));
                before != self.entries.len()
            }
        };
        if !changed {
            return fx;
        }
        self.start_next(&mut fx);
        fx.push(Effect::Emit(Event::QueueChanged(self.snapshot())));
        if !was_idle && self.is_idle() {
            fx.extend(self.drain());
        }
        fx
    }

    /// 현재 상태(`queue:changed`·`bootstrap.queue`).
    pub fn snapshot(&self) -> QueueSnapshot {
        let mut summary = QueueSummary::default();
        for e in &self.entries {
            match e.state {
                ItemState::Waiting => summary.waiting += 1,
                ItemState::Running => summary.running += 1,
                ItemState::Failed { .. } => summary.failed += 1,
                _ => {}
            }
        }
        let items = self
            .entries
            .iter()
            .map(|e| QueueItem {
                id: e.spec.id,
                url: e.spec.url.clone(),
                title: e.title.clone(),
                format: e.spec.format,
                state: e.state.clone(),
            })
            .collect();
        QueueSnapshot {
            items,
            paused: self.paused,
            summary,
        }
    }

    /// 대기·진행 항목이 없음 — F2 도구 교체 허용 판정.
    pub fn is_idle(&self) -> bool {
        !self
            .entries
            .iter()
            .any(|e| matches!(e.state, ItemState::Waiting | ItemState::Running))
    }

    /// 진행 중 항목이 있음 — F13 종료 확인 모달 판정.
    pub fn is_running(&self) -> bool {
        self.entries.iter().any(|e| e.state == ItemState::Running)
    }

    fn exited(&mut self, id: ItemId, exit: Exit, fx: &mut Vec<Effect>) -> bool {
        let run = self.run;
        let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.spec.id == id && e.state == ItemState::Running)
        else {
            return false;
        };
        e.run = run;
        e.state = match exit {
            _ if e.skip => ItemState::Skipped,
            Exit::Done { already_exists } => ItemState::Done { already_exists },
            Exit::Failed(reason) => {
                self.paused |= reason == FailureReason::ToolMissing;
                ItemState::Failed { reason }
            }
        };
        let reason = match &e.state {
            ItemState::Done { .. } => {
                self.run_done += 1;
                None
            }
            ItemState::Failed { reason } => {
                self.run_failed += 1;
                Some(reason.clone())
            }
            _ => return true,
        };
        fx.push(Effect::Emit(Event::ItemFinished(ItemFinished {
            id,
            title: e.title.clone(),
            ok: reason.is_none(),
            reason,
        })));
        true
    }

    fn skip(&mut self, id: ItemId, fx: &mut Vec<Effect>) {
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.spec.id == id && e.state == ItemState::Running && !e.skip)
        {
            e.skip = true;
            fx.push(Effect::Kill(id));
        }
    }

    fn stop_all(&mut self, fx: &mut Vec<Effect>) -> bool {
        if self.paused {
            return false;
        }
        self.paused = true;
        if let Some(id) = self
            .entries
            .iter()
            .find(|e| e.state == ItemState::Running)
            .map(|e| e.spec.id)
        {
            self.skip(id, fx);
        }
        true
    }

    fn retry(&mut self, id: ItemId) -> bool {
        let Some(i) = self.position(id, |s| {
            matches!(s, ItemState::Failed { .. } | ItemState::Skipped)
        }) else {
            return false;
        };
        let mut e = self.entries.remove(i);
        // 이번 구간 실패를 다시 받으면 실패 집계에서 뺀다(끝난 상태만 센다).
        if e.run == self.run && matches!(e.state, ItemState::Failed { .. }) {
            self.run_failed -= 1;
        }
        e.state = ItemState::Waiting;
        e.skip = false;
        self.entries.push(e);
        true
    }

    fn position(&self, id: ItemId, pred: impl Fn(&ItemState) -> bool) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.spec.id == id && pred(&e.state))
    }

    fn start_next(&mut self, fx: &mut Vec<Effect>) {
        if self.paused || self.is_running() {
            return;
        }
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.state == ItemState::Waiting)
        {
            e.state = ItemState::Running;
            fx.push(Effect::Start(e.spec.clone()));
        }
    }

    /// 큐가 비었을 때: 이번 구간에 끝난 완료·실패 수로 `queue:drained` 를 만들고 구간을 넘긴다.
    /// 둘 다 0 이면(건너뜀·삭제만) 이벤트 없이 구간만 넘긴다(F8).
    fn drain(&mut self) -> Option<Effect> {
        let counts = QueueDrained {
            done: std::mem::take(&mut self.run_done),
            failed: std::mem::take(&mut self.run_failed),
        };
        self.run += 1;
        (counts.done + counts.failed > 0).then_some(Effect::Emit(Event::QueueDrained(counts)))
    }
}
