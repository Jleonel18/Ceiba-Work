//! The backlog view of a project (E6-4, D57): the active sprint, the
//! planned ones and the backlog, each with its stories, tasks and bugs in
//! the order of the project (D54).
//!
//! Whoever writes orders a row by dragging it within its own section, as a
//! card of the board: a mouse or a pen once it moves a few pixels, a finger
//! once it holds it for [`HOLD`]; Escape puts it back. «Subir» and «Bajar»
//! do the same from the keyboard. A click on a row opens its panel.
//!
//! Next to the sections, the panel «Épicas» (D95) says how far each epic is
//! and leaves only the issues of the one chosen.

use ceiba_ui::Msg;
use ceiba_ui::gateway::{BoardIssue, IssueId, Sprint, SprintState, StatusGroup};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::{CardMoveNotice, EpicFilter};
use ceiba_ui::screens::timeline::Progress;
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::board::{
    EdgeScroll, HOLD, IssuePanelDialog, SLOP, TOUCH_SLOP, around, board_notice, bt, card_box,
    elements, menu_icon, type_class, type_name,
};
use super::{FailureNotice, NoticeBox, focus, store};
use crate::store::Store;
use crate::texts::{self, BacklogTexts};

fn blt() -> &'static BacklogTexts {
    &store().texts().backlog
}

/// What the last row dropped, or moved with «Subir» or «Bajar», answered
/// (E6-4, D57), in the words of the backlog view. The issues are read again
/// by themselves; if that read fails, its own notice offers «Volver a
/// intentar».
fn row_move_notice() -> Option<impl IntoView> {
    store()
        .project(|page| page.board().card_move_notice())
        .map(|notice| match notice {
            // A rank keeps the status: a column going away is no reason,
            // and the issue did change meanwhile.
            CardMoveNotice::ChangedMeanwhile | CardMoveNotice::StatusGone => {
                card_box(move || blt().row_changed_meanwhile)
            }
            CardMoveNotice::RankExhausted => card_box(move || blt().row_rank_exhausted),
            CardMoveNotice::Unreachable => card_box(move || blt().row_unreachable),
            CardMoveNotice::OutcomeUnknown => card_box(move || blt().row_outcome_unknown),
            CardMoveNotice::NotAllowed => card_box(move || blt().row_not_allowed),
            CardMoveNotice::IssueGone => card_box(move || blt().row_issue_gone),
            CardMoveNotice::Failed(failure) => view! {
                <div class="card-notice">
                    <FailureNotice failure=failure/>
                </div>
            }
            .into_any(),
        })
}

/// The heading of a section: the name of its sprint, or «Backlog».
fn section_title(sprint: Option<&Sprint>, texts: &BacklogTexts) -> String {
    sprint.map_or_else(|| texts.backlog.to_owned(), |sprint| sprint.name.clone())
}

/// The tag next to the heading of a sprint: active or planned.
fn section_state(sprint: Option<&Sprint>, texts: &BacklogTexts) -> Option<&'static str> {
    match sprint?.state {
        SprintState::Active => Some(texts.active),
        SprintState::Planned => Some(texts.planned),
        SprintState::Closed => None,
    }
}

/// A row as the view draws it: the issue and the name and group of its
/// status, from the workflow of the board.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    issue: BoardIssue,
    status: Option<(String, StatusGroup)>,
}

/// Where a dragged row would land: the gap among the other rows of its
/// section (0 is above the first), and the row right below that gap, if
/// any, to draw the gap.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RowTarget {
    gap: usize,
    below: Option<IssueId>,
}

/// A drag of a row on its way.
#[derive(Debug, Clone, PartialEq)]
struct RowDrag {
    issue: IssueId,
    pointer: i32,
    /// The edges of the window that may scroll the page.
    edges: EdgeScroll,
    target: Option<RowTarget>,
}

/// A row pressed that has not lifted yet: a mouse or a pen until it moves
/// [`SLOP`], a finger until it holds [`HOLD`].
#[derive(Debug, Clone)]
struct Press {
    issue: IssueId,
    pointer: i32,
    x: f64,
    y: f64,
    /// Where the pointer is now: a finger may wander a little while it
    /// holds, and the drag starts where it is when it lifts (D58).
    now_y: f64,
    touch: bool,
}

/// The state of a drag of a row, shared by the rows of the view, as the
/// cards of the board share theirs (D54).
#[derive(Clone, Copy)]
struct RowDragging {
    /// Taken once: the timer of [`HOLD`] and the listener of Escape run
    /// outside the components, where the context is out of reach.
    store: Store,
    drag: RwSignal<Option<RowDrag>>,
    press: StoredValue<Option<Press>>,
    hold: StoredValue<Option<TimeoutHandle>>,
    /// The click that follows a drag is not a click: it opens no panel.
    swallow_click: StoredValue<bool>,
    /// The «Subir» (`false`) or «Bajar» (`true`) of a row that the keyboard
    /// pressed: the row is drawn again when its new rank arrives, and the
    /// button takes the focus back each time, until the focus goes
    /// elsewhere (D57.7).
    refocus: StoredValue<Option<(IssueId, bool)>>,
}

impl RowDragging {
    fn new() -> Self {
        Self {
            store: store(),
            drag: RwSignal::new(None),
            press: StoredValue::new(None),
            hold: StoredValue::new(None),
            swallow_click: StoredValue::new(false),
            refocus: StoredValue::new(None),
        }
    }

    /// Gives the focus back to the «Subir» or «Bajar» of `issue` once it
    /// is drawn, if it was the last one pressed.
    fn restore_focus(self, issue: &IssueId) {
        let Some((pressed, below)) = self.refocus.try_get_value().flatten() else {
            return;
        };
        if pressed != *issue {
            return;
        }
        let selector = order_button(&pressed, below);
        request_animation_frame(move || focus(&selector));
    }

    /// «Subir» or «Bajar» of `issue` pressed: its order is sent, and the
    /// button keeps the focus wherever the row goes.
    fn order_pressed(self, issue: IssueId, below: bool) {
        self.refocus.set_value(Some((issue.clone(), below)));
        self.store.send(if below {
            Msg::BacklogMoveDownPressed(issue.clone())
        } else {
            Msg::BacklogMoveUpPressed(issue.clone())
        });
        self.restore_focus(&issue);
    }

    /// The focus left a «Subir» or «Bajar» for another element: it is no
    /// longer given back. Leaving it because the row was drawn again
    /// gives no element it goes to.
    fn focus_left(self, ev: &ev::FocusEvent) {
        if ev.related_target().is_some() {
            self.refocus.set_value(None);
        }
    }

    fn holds(self, issue: &IssueId) -> bool {
        self.drag
            .try_with_untracked(|drag| drag.as_ref().is_some_and(|drag| drag.issue == *issue))
            .unwrap_or(false)
            || self
                .press
                .try_with_value(|press| press.as_ref().is_some_and(|press| press.issue == *issue))
                .unwrap_or(false)
    }

    fn is_busy(self) -> bool {
        self.drag
            .try_with_untracked(Option::is_some)
            .unwrap_or(false)
            || self.press.try_with_value(Option::is_some).unwrap_or(false)
    }

    fn forget_press(self) {
        self.press.try_set_value(None);
        if let Some(handle) = self.hold.try_update_value(Option::take).flatten() {
            handle.clear();
        }
    }

    /// A pointer pressed on a row: it lifts once it moves (a mouse, a pen)
    /// or once it holds still (a finger). A press on its buttons is theirs.
    fn pressed(self, ev: &ev::PointerEvent, issue: IssueId) {
        self.forget_press();
        if !on_button(ev.target()) {
            self.refocus.set_value(None);
        }
        self.swallow_click.set_value(false);
        if ev.button() != 0
            || on_button(ev.target())
            || self.drag.with_untracked(Option::is_some)
            || !self.store.peek_project(|page| page.can_drag_backlog())
        {
            return;
        }
        let Some(row) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let press = Press {
            issue,
            pointer: ev.pointer_id(),
            x: f64::from(ev.client_x()),
            y: f64::from(ev.client_y()),
            now_y: f64::from(ev.client_y()),
            touch: ev.pointer_type() == "touch",
        };
        let touch = press.touch;
        self.press.set_value(Some(press));
        if !touch {
            let _ = row.set_pointer_capture(ev.pointer_id());
            return;
        }
        let timer = set_timeout_with_handle(
            move || {
                self.hold.set_value(None);
                let Some(press) = self.press.try_update_value(Option::take).flatten() else {
                    return;
                };
                if self.store.peek_project(|page| page.can_drag_backlog()) {
                    self.start(press.issue, press.pointer, &row, press.now_y);
                }
            },
            HOLD,
        )
        .ok();
        self.hold.set_value(timer);
    }

    fn moved(self, ev: &ev::PointerEvent) {
        let pointer = ev.pointer_id();
        let (x, y) = (f64::from(ev.client_x()), f64::from(ev.client_y()));
        if self
            .drag
            .with_untracked(|drag| drag.as_ref().is_some_and(|drag| drag.pointer == pointer))
        {
            ev.prevent_default();
            self.follow(y);
            return;
        }
        let Some(press) = self
            .press
            .get_value()
            .filter(|press| press.pointer == pointer)
        else {
            return;
        };
        let distance = (x - press.x).hypot(y - press.y);
        if press.touch {
            // The finger moved before the hold: the page scrolls.
            if distance > TOUCH_SLOP {
                self.forget_press();
            } else {
                self.press.update_value(|held| {
                    if let Some(held) = held {
                        held.now_y = y;
                    }
                });
            }
        } else if distance >= SLOP {
            self.forget_press();
            let Some(row) = ev
                .current_target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            ev.prevent_default();
            self.start(press.issue, pointer, &row, y);
        }
    }

    fn start(self, issue: IssueId, pointer: i32, row: &web_sys::Element, y: f64) {
        let _ = row.set_pointer_capture(pointer);
        self.swallow_click.set_value(true);
        self.drag.set(Some(RowDrag {
            issue,
            pointer,
            edges: EdgeScroll::new(y),
            target: None,
        }));
        self.follow(y);
    }

    fn released(self, ev: &ev::PointerEvent) {
        let pointer = ev.pointer_id();
        if self
            .drag
            .with_untracked(|drag| drag.as_ref().is_some_and(|drag| drag.pointer == pointer))
        {
            self.end(true);
        } else {
            self.forget_press();
        }
    }

    /// Ends the drag: drops the row in its gap, or puts it back (Escape, a
    /// pointer cancelled).
    fn end(self, drop: bool) {
        self.forget_press();
        let Some(drag) = self.drag.try_get_untracked().flatten() else {
            return;
        };
        self.drag.try_set(None);
        let selector = format!(".backlog-row[data-issue=\"{}\"]", drag.issue.0);
        if let Some(row) = document().query_selector(&selector).ok().flatten()
            && row.has_pointer_capture(drag.pointer)
        {
            let _ = row.release_pointer_capture(drag.pointer);
        }
        if let (true, Some(target)) = (drop, drag.target) {
            self.store.send(Msg::BacklogRowDropped {
                issue: drag.issue,
                gap: target.gap,
            });
        }
    }

    /// Follows the pointer: the gap among the rows of its own section it is
    /// nearest to; the page scrolls near the top and bottom of the window.
    fn follow(self, y: f64) {
        let Some(mut drag) = self.drag.get_untracked() else {
            return;
        };
        let edges = drag.edges;
        scroll_near_edges(y, &mut drag.edges);
        let target = row_target(&drag.issue, y);
        if drag.target != target || drag.edges != edges {
            drag.target = target;
            self.drag.set(Some(drag));
        }
    }
}

/// The selector of the «Subir» (`below` false) or «Bajar» of a row.
fn order_button(issue: &IssueId, below: bool) -> String {
    let which = if below { "move-down" } else { "move-up" };
    format!(".backlog-row[data-issue=\"{}\"] .{which}", issue.0)
}

/// Whether a press began on a button of the row («Subir», «Bajar»).
fn on_button(target: Option<web_sys::EventTarget>) -> bool {
    target
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|element| element.closest("button").ok().flatten())
        .is_some()
}

/// Scrolls the page while a drag nears the top or the bottom of the
/// window: a long section does not fit on a phone. Only once that edge is
/// armed (D58).
fn scroll_near_edges(y: f64, edges: &mut EdgeScroll) {
    let window = window();
    let height = window
        .inner_height()
        .ok()
        .and_then(|height| height.as_f64())
        .unwrap_or_default();
    if height <= 0.0 {
        return;
    }
    let step = edges.scroll(y, 0.0, height);
    if step != 0.0 {
        window.scroll_by_with_x_and_y(0.0, step);
    }
}

/// Where a row dragged to the height `y` would land in its own section:
/// the gap whose rows' middles it lies between, counted without the
/// dragged row. Above the section it is the first gap; below, the last.
fn row_target(issue: &IssueId, y: f64) -> Option<RowTarget> {
    let selector = format!(".backlog-row[data-issue=\"{}\"]", issue.0);
    let row = document().query_selector(&selector).ok().flatten()?;
    let list = row.closest(".backlog-rows").ok().flatten()?;
    let mut gap = 0;
    let mut below = None;
    for other in elements(&list, ".backlog-row[data-issue]") {
        let Some(id) = other.get_attribute("data-issue") else {
            continue;
        };
        if id == issue.0 {
            continue;
        }
        let rect = other.get_bounding_client_rect();
        if y < rect.top() + rect.height() / 2.0 {
            below = Some(IssueId(id));
            break;
        }
        gap += 1;
    }
    Some(RowTarget { gap, below })
}

#[component]
pub fn BacklogTab() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Loading,
        Failed,
        Loaded,
    }
    // The workflow names the statuses; the sections need the issues and
    // the sprints (D57.2).
    let state = Memo::new(move |_| {
        store.project(|page| match page.board().workflow() {
            Loadable::Failed => Some(State::Failed),
            Loadable::Loaded(_) if page.backlog_sections().is_some() => Some(State::Loaded),
            _ => Some(State::Loading),
        })
    });
    let issues_failed = Memo::new(move |_| store.project(|page| page.board().issues_failed()));
    let sprints_failed =
        Memo::new(move |_| store.project(|page| matches!(page.sprints(), Loadable::Failed)));
    let panel = Memo::new(move |_| store.project(|page| page.board().panel().is_some()));
    let read_failures = move || {
        view! {
            {move || issues_failed.get().then(|| view! {
                <div class="notice-row">
                    <NoticeBox notice=move || bt().issues_failed dot="dot signal"/>
                    <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryIssuesPressed)>
                        {move || bt().try_again}
                    </button>
                </div>
            })}
            {move || sprints_failed.get().then(|| view! {
                <div class="notice-row">
                    <NoticeBox notice=move || blt().sprints_failed dot="dot signal"/>
                    <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetrySprintsPressed)>
                        {move || bt().try_again}
                    </button>
                </div>
            })}
        }
    };
    let body = move || {
        match state.get() {
        Some(State::Loaded) => view! {
            <div class="backlog-page">
                <Epics/>
                <Sections/>
            </div>
        }
        .into_any(),
        Some(State::Failed) => view! {
            <div class="failed">
                <NoticeBox notice=move || bt().failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>{move || t().retry}</button>
            </div>
        }
        .into_any(),
        // Still reading, unless a read failed: its notice offers to retry.
        _ => (!issues_failed.get() && !sprints_failed.get())
            .then(|| view! { <p class="loading" aria-busy="true">{move || blt().loading}</p> })
            .into_any(),
    }
    };
    view! {
        <div class="status" role="status">{board_notice}{row_move_notice}{read_failures}</div>
        {body}
        {move || panel.get().then(|| view! { <IssuePanelDialog/> })}
    }
}

/// How much of an epic is done, in per cent: only what is done entirely
/// fills it.
fn filled(progress: Progress) -> usize {
    (progress.done * 100)
        .checked_div(progress.total)
        .unwrap_or_default()
}

/// How far an epic is, in words.
fn progress_words(progress: Progress, texts: &BacklogTexts) -> String {
    if progress.total == 0 {
        return texts.epic_empty.to_owned();
    }
    let (before, of, after) = texts.epic_progress;
    format!("{before}{}{of}{}{after}", progress.done, progress.total)
}

/// The epics of the project with their progress, to leave only the issues
/// of one in the sections (E6-4, D95). Without epics there is nothing to
/// choose, and no panel. On a phone it is folded behind the one chosen.
#[component]
fn Epics() -> impl IntoView {
    let store = store();
    let open = RwSignal::new(false);
    let epics = Memo::new(move |_| {
        store.project(|page| {
            page.backlog_epics()
                .into_iter()
                .map(|epic| {
                    let issue = epic.issue;
                    (
                        issue.id.clone(),
                        issue.key.clone(),
                        issue.title.clone(),
                        epic.progress,
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    let any = Memo::new(move |_| epics.with(|epics| !epics.is_empty()));
    let chosen = Memo::new(move |_| store.project(|page| page.board().epic_filter().clone()));
    let choose = move |epic: EpicFilter| {
        store.send(Msg::BacklogEpicChosen(epic));
        // On a phone the list folds, with the button pressed in it.
        if open.get_untracked() {
            open.set(false);
            focus(".epics-toggle");
        }
    };
    let chosen_name = move || {
        chosen.with(|chosen| match chosen {
            EpicFilter::All => blt().all_epics.to_owned(),
            EpicFilter::Without => blt().without_epic.to_owned(),
            EpicFilter::Epic(id) => epics.with(|epics| {
                epics
                    .iter()
                    .find(|(epic, ..)| epic == id)
                    .map(|(_, _, title, _)| title.clone())
                    .unwrap_or_default()
            }),
        })
    };
    let pressed = move |epic: EpicFilter| move || chosen.with(|chosen| *chosen == epic).to_string();
    move || {
        any.get().then(|| {
            view! {
                <section class="epics" class:unfolded=move || open.get() aria-labelledby="epics-title">
                    <h2 class="label" id="epics-title">{move || blt().epics}</h2>
                    <button type="button" class="btn second epics-toggle" aria-controls="epics-list"
                        aria-expanded=move || open.get().to_string()
                        on:click=move |_| open.update(|open| *open = !*open)>
                        <span>{move || blt().epics}": "{chosen_name}</span>
                        {menu_icon("M3 6l5 5 5-5")}
                    </button>
                    <div class="filters" id="epics-list" role="group" aria-labelledby="epics-title">
                        <button type="button" class="filter" aria-pressed=pressed(EpicFilter::All)
                            on:click=move |_| choose(EpicFilter::All)>
                            {move || blt().all_epics}
                        </button>
                        <For
                            each=move || epics.get()
                            key=|epic| epic.clone()
                            children=move |(id, key, title, progress)| {
                                let epic = EpicFilter::Epic(id.clone());
                                let choice = epic.clone();
                                let named = format!("{key} · {title}");
                                let opened = id.clone();
                                view! {
                                    <div class="epic" data-epic=id.0.clone()>
                                        <button type="button" class="filter" aria-pressed=pressed(epic)
                                            on:click=move |_| choose(choice.clone())>
                                            <span class="epic-title">{title}</span>
                                            <span class="epic-bar" aria-hidden="true">
                                                <i style:width=format!("{}%", filled(progress))></i>
                                            </span>
                                            <span class="epic-progress">{move || progress_words(progress, blt())}</span>
                                        </button>
                                        <button type="button" class="epic-open"
                                            aria-label=move || around(blt().open_epic, &named)
                                            on:click=move |_| store.send(Msg::IssueOpened(opened.clone()))>
                                            {key}
                                        </button>
                                    </div>
                                }
                            }
                        />
                        <button type="button" class="filter" aria-pressed=pressed(EpicFilter::Without)
                            on:click=move |_| choose(EpicFilter::Without)>
                            {move || blt().without_epic}
                        </button>
                    </div>
                </section>
            }
        })
    }
}

#[component]
fn Sections() -> impl IntoView {
    let store = store();
    let rows = RowDragging::new();
    // Escape puts a dragged row back, wherever the focus is (D57.7).
    let escape = window_event_listener(ev::keydown, move |ev: ev::KeyboardEvent| {
        if ev.key() == "Escape" && rows.is_busy() {
            ev.prevent_default();
            rows.end(false);
        }
    });
    on_cleanup(move || {
        escape.remove();
        rows.end(false);
    });
    let writes = Memo::new(move |_| store.project(|page| page.writes()));
    // Only a change of the sections themselves draws them again.
    let sections = Memo::new(move |_| {
        store.project(|page| {
            page.backlog_sections()
                .map(|sections| {
                    sections
                        .into_iter()
                        .map(|section| section.sprint.cloned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    view! {
        {move || writes.get().then(|| view! {
            <p class="sr-only" id="backlog-help">{move || blt().row_help}</p>
        })}
        <div class="backlog" role="list" aria-label=move || blt().sections_label
            class:dragging=move || rows.drag.with(Option::is_some)>
            <For
                each=move || sections.get()
                key=|sprint| sprint.as_ref().map(|sprint| (sprint.id.clone(), sprint.name.clone(), sprint.state == SprintState::Active))
                children=move |sprint| view! { <Section sprint=sprint rows=rows/> }
            />
        </div>
    }
}

#[component]
fn Section(sprint: Option<Sprint>, rows: RowDragging) -> impl IntoView {
    let store = store();
    let id = sprint.as_ref().map(|sprint| sprint.id.clone());
    let heading_id = format!("backlog-{}", id.as_deref().unwrap_or("none"));
    let labelled_by = heading_id.clone();
    // The rows of the section, in order, with the name of their status.
    let list = {
        let id = id.clone();
        Memo::new(move |_| {
            store.project(|page| {
                let board = page.board();
                let rows: Vec<Row> = page
                    .backlog_sections()
                    .and_then(|sections| {
                        sections.into_iter().find(|section| {
                            section.sprint.map(|sprint| sprint.id.as_str()) == id.as_deref()
                        })
                    })
                    .map(|section| {
                        section
                            .issues
                            .into_iter()
                            .map(|issue| Row {
                                issue: issue.clone(),
                                status: board
                                    .status(&issue.status)
                                    .map(|column| (column.name.clone(), column.group)),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                (rows, page.writes())
            })
        })
    };
    let count = move || {
        let n = list.with(|(rows, _)| rows.len());
        around(blt().count, &n.to_string())
    };
    let empty = move || {
        list.with(|(rows, _)| rows.is_empty())
            .then(|| view! { <li class="backlog-empty">{move || blt().empty}</li> })
    };
    // The gap at the end of the section, below every other row.
    let gap_at_end = move || {
        rows.drag.with(|drag| {
            drag.as_ref().is_some_and(|drag| {
                drag.target
                    .as_ref()
                    .is_some_and(|target| target.below.is_none())
                    && list.with_untracked(|(list, _)| {
                        list.iter().any(|row| row.issue.id == drag.issue)
                    })
            })
        })
    };
    let title = {
        let sprint = sprint.clone();
        move || section_title(sprint.as_ref(), blt())
    };
    let state = {
        let sprint = sprint.clone();
        move || section_state(sprint.as_ref(), blt())
    };
    let active = sprint
        .as_ref()
        .is_some_and(|sprint| sprint.state == SprintState::Active);
    view! {
        <section class="backlog-section" role="listitem" aria-labelledby=labelled_by
            data-sprint=id.clone().unwrap_or_default()
            class:active=active>
            <div class="backlog-head">
                <h2 id=heading_id>{title}</h2>
                {move || state().map(|state| view! { <span class="sprint-state">{state}</span> })}
                <span class="backlog-count">{count}</span>
            </div>
            <ol class="backlog-rows" class:gap-end=gap_at_end>
                {empty}
                <For
                    each=move || {
                        let (list, writes) = list.get();
                        list.into_iter().map(move |row| (row, writes)).collect::<Vec<_>>()
                    }
                    key=|(row, writes)| {
                        (row.issue.id.clone(), row.issue.revision, row.issue.rank.clone(), row.status.clone(), *writes)
                    }
                    children=move |(row, writes)| view! { <BacklogRow row=row writes=writes rows=rows/> }
                />
            </ol>
        </section>
    }
}

/// A row of the backlog view: the key, the type, the title and the status
/// of an issue. A click opens its panel; whoever writes drags it within its
/// section, or moves it one place with «Subir» and «Bajar».
#[component]
fn BacklogRow(row: Row, writes: bool, rows: RowDragging) -> impl IntoView {
    let store = store();
    let issue = row.issue;
    let id = issue.id.clone();
    let issue_type = issue.issue_type;
    let key = issue.key.clone();
    let label = format!("{} · {}", issue.key, issue.title);
    let status = row.status.map(|(name, group)| {
        view! {
            <span class="backlog-status">
                <i class=texts::group_mark(group) aria-hidden="true"></i>
                <span class="sr-only">{let name = name.clone(); move || around(blt().status_of, &name)}</span>
                <span aria-hidden="true">{name}</span>
            </span>
        }
    });
    let content = view! {
        <span class="key">{issue.key.clone()}</span>
        <span class=type_class(issue_type)>{move || type_name(issue_type)}</span>
        <span class="backlog-title">{issue.title.clone()}</span>
        {status}
    };
    let typed = id.clone();
    let open_on_key = move |ev: ev::KeyboardEvent| {
        if ev.key() == "Enter" || ev.key() == " " {
            ev.prevent_default();
            store.send(Msg::IssueOpened(typed.clone()));
        }
    };
    let opened = id.clone();
    let open = move |ev: ev::MouseEvent| {
        if rows.swallow_click.get_value() {
            rows.swallow_click.set_value(false);
            return;
        }
        // «Subir» and «Bajar» answer their own clicks.
        if on_button(ev.target()) {
            return;
        }
        store.send(Msg::IssueOpened(opened.clone()));
    };
    if !writes {
        return view! {
            <li class="backlog-row" data-issue=id.0.clone() on:click=open>
                <div class="backlog-open" role="button" tabindex="0" aria-label=label on:keydown=open_on_key>
                    {content}
                </div>
            </li>
        }
        .into_any();
    }
    // Drawn again after «Subir» or «Bajar» (its rank is part of its key):
    // the button pressed takes the focus back.
    rows.restore_focus(&id);
    // A row that leaves the view while it is pressed or dragged puts the
    // drag away.
    {
        let id = id.clone();
        on_cleanup(move || {
            if rows.holds(&id) {
                rows.end(false);
            }
        });
    }
    let draggable = Memo::new(move |_| store.project(|page| page.can_drag_backlog()));
    let can_up = {
        let id = id.clone();
        Memo::new(move |_| store.project(|page| page.can_move_up_in_backlog(&id)))
    };
    let can_down = {
        let id = id.clone();
        Memo::new(move |_| store.project(|page| page.can_move_down_in_backlog(&id)))
    };
    let lifted = {
        let id = id.clone();
        move || {
            rows.drag
                .with(|drag| drag.as_ref().is_some_and(|drag| drag.issue == id))
        }
    };
    let gap_above = {
        let id = id.clone();
        move || {
            rows.drag.with(|drag| {
                drag.as_ref().is_some_and(|drag| {
                    drag.issue != id
                        && drag
                            .target
                            .as_ref()
                            .is_some_and(|target| target.below.as_ref() == Some(&id))
                })
            })
        }
    };
    // Dropped, with its new order on its way.
    let waiting = {
        let id = id.clone();
        Memo::new(move |_| store.project(|page| page.board().moving_card() == Some(&id)))
    };
    let (up, down, pressed) = (id.clone(), id.clone(), id.clone());
    let (up_key, down_key) = (key.clone(), key);
    view! {
        <li class="backlog-row" data-issue=id.0.clone()
            aria-busy=move || waiting.get().to_string()
            class:draggable=move || draggable.get()
            class:lifted=lifted
            class:gap-above=gap_above
            class:waiting=move || waiting.get()
            on:click=open
            on:pointerdown=move |ev: ev::PointerEvent| rows.pressed(&ev, pressed.clone())
            on:pointermove=move |ev: ev::PointerEvent| rows.moved(&ev)
            on:pointerup=move |ev: ev::PointerEvent| rows.released(&ev)
            on:pointercancel=move |_| rows.end(false)
            on:lostpointercapture=move |_| rows.end(false)
            // A finger that lifted a row drags it; the page stays put.
            on:touchmove=move |ev| {
                if rows.drag.with_untracked(Option::is_some) {
                    ev.prevent_default();
                }
            }
            // Holding a finger on a row opens no menu of the browser.
            on:contextmenu=move |ev| {
                if rows.is_busy() {
                    ev.prevent_default();
                }
            }>
            <div class="backlog-open" role="button" tabindex="0" aria-label=label
                aria-roledescription=move || blt().row_role
                aria-describedby="backlog-help"
                on:keydown=open_on_key>
                {content}
            </div>
            <div class="backlog-order">
                <button class="btn second small move-up" type="button"
                    aria-label=move || around(blt().move_up_of, &up_key)
                    aria-disabled=move || (!can_up.get()).to_string()
                    on:focusout=move |ev| rows.focus_left(&ev)
                    on:click=move |_| {
                        if store.peek_project(|page| page.can_move_up_in_backlog(&up)) {
                            rows.order_pressed(up.clone(), false);
                        }
                    }>
                    {menu_icon("M3 10l5-5 5 5")}<span class="label-text">{move || blt().move_up}</span>
                </button>
                <button class="btn second small move-down" type="button"
                    aria-label=move || around(blt().move_down_of, &down_key)
                    aria-disabled=move || (!can_down.get()).to_string()
                    on:focusout=move |ev| rows.focus_left(&ev)
                    on:click=move |_| {
                        if store.peek_project(|page| page.can_move_down_in_backlog(&down)) {
                            rows.order_pressed(down.clone(), true);
                        }
                    }>
                    {menu_icon("M3 6l5 5 5-5")}<span class="label-text">{move || blt().move_down}</span>
                </button>
            </div>
        </li>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts;
    use ceiba_ui::Language;

    fn sprint(state: SprintState) -> Sprint {
        Sprint {
            id: "s".to_owned(),
            name: "Sprint 1".to_owned(),
            goal: None,
            start_date: None,
            end_date: None,
            state,
            revision: 1,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn a_section_is_named_by_its_sprint_or_backlog() {
        let spanish = &texts::of(Language::Spanish).backlog;
        let english = &texts::of(Language::English).backlog;
        assert_eq!(section_title(None, spanish), "Backlog");
        assert_eq!(
            section_title(Some(&sprint(SprintState::Planned)), english),
            "Sprint 1"
        );
        assert_eq!(
            section_state(Some(&sprint(SprintState::Active)), spanish),
            Some("Sprint activo")
        );
        assert_eq!(
            section_state(Some(&sprint(SprintState::Planned)), english),
            Some("Planned")
        );
        assert_eq!(section_state(None, spanish), None);
        assert_eq!(around(spanish.count, "3"), "3 tareas");
        assert_eq!(around(english.count, "3"), "3 issues");
    }

    #[test]
    fn an_epic_says_how_much_of_it_is_done() {
        let spanish = &texts::of(Language::Spanish).backlog;
        let english = &texts::of(Language::English).backlog;
        let some = Progress { done: 2, total: 3 };
        assert_eq!(filled(some), 66);
        assert_eq!(progress_words(some, spanish), "2 de 3 terminadas");
        assert_eq!(progress_words(some, english), "2 of 3 done");
        let none = Progress::default();
        assert_eq!(filled(none), 0);
        assert_eq!(progress_words(none, spanish), "Sin tareas");
        assert_eq!(progress_words(none, english), "No issues");
    }
}
