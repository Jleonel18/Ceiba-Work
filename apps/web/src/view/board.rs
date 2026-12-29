//! The board of a project, where its admin configures the workflow (E5-1),
//! as approved in `docs/mockups/proyecto-flujo.html` (D39).
//!
//! Each status is a column. Its admin moves a column by dragging its handle
//! (with the mouse, or holding it with a finger) or from its menu with the
//! keyboard, renames it in its header, regroups it, makes it the default
//! done status or removes it from its menu, and adds statuses with the last
//! column. On a phone the columns scroll sideways inside the board; the
//! page never does.

use std::time::Duration;

use ceiba_ui::gateway::{
    AccountId, BoardIssue, BoardMode, BoardStatus, IssueHistoryEntry, IssueHistoryKind, IssueId,
    IssueType, Priority, ProjectId, ProjectRole, StatusGroup, StatusId,
};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::{
    BoardNotice, BoardScope, CardMoveNotice, ColumnNameError, DraftColumn, DraftStatus, EditField,
    IssueCommentError, IssueCommentNotice, IssueDeleteNotice, IssueEditError, IssueEditForm,
    IssueEditNotice, IssueFormNotice, IssueMoveNotice, IssuePanelTab, IssueTitleError,
    IssueWatchNotice, ParentError, StatusNameError,
};
use ceiba_ui::screens::project::{ProjectMember, ProjectPage, SprintLabel};
use ceiba_ui::{Msg, Route};
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::ai::SummarizeIssue;
use super::attachments::Attachments;
use super::dialogs::{CloseButton, Modal};
use super::github::IssueGitHubSection;
use super::organization::ConfirmFoot;
use super::{
    FailureNotice, NoticeBox, PlusIcon, Spinner, TextNotice, focus, focus_first_item, menu_keys,
    store,
};
use crate::address;
use crate::store::Store;
use crate::texts::{self, BoardTexts, Notice};
use crate::time;

const GROUPS: [StatusGroup; 3] = [
    StatusGroup::ToDo,
    StatusGroup::InProgress,
    StatusGroup::Done,
];

/// How long a finger holds the handle before the column lifts (D39), so
/// that a touch never starts a drag by accident.
pub(super) const HOLD: Duration = Duration::from_millis(220);

/// How close to the edge of the board the pointer must be to scroll it
/// while dragging, and how far each move scrolls it.
pub(super) const EDGE: f64 = 48.0;
pub(super) const STEP: f64 = 14.0;

/// How far the pointer must move toward an edge, from where the drag
/// started, before that edge scrolls when the drag started next to it
/// (D58): such a drag does not scroll the board, or the page, by itself.
pub(super) const ARM: f64 = 16.0;

/// Which ends of an axis may scroll a drag (D58). The drag starts where the
/// pointer is when the card, the row or the column lifts. An end arms once
/// the pointer is outside its [`EDGE`] band, or has moved [`ARM`] toward it
/// from the start, and stays armed for the rest of the drag: a drag that
/// starts next to an edge does not scroll by itself, but moving away and
/// coming back does, anywhere in the band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EdgeScroll {
    start: f64,
    low: bool,
    high: bool,
}

impl EdgeScroll {
    pub(super) fn new(start: f64) -> Self {
        Self {
            start,
            low: false,
            high: false,
        }
    }

    /// How far a drag at `at` scrolls along an axis that ends at `low` and
    /// `high`: back near the low end, forward near the high one (D39), each
    /// once armed.
    pub(super) fn scroll(&mut self, at: f64, low: f64, high: f64) -> f64 {
        if at >= low + EDGE || at <= self.start - ARM {
            self.low = true;
        }
        if at <= high - EDGE || at >= self.start + ARM {
            self.high = true;
        }
        if at < low + EDGE && self.low {
            -STEP
        } else if at > high - EDGE && self.high {
            STEP
        } else {
            0.0
        }
    }
}

pub(super) fn bt() -> &'static BoardTexts {
    &store().texts().board
}

pub(super) fn around(pair: (&str, &str), value: &str) -> String {
    format!("{}{value}{}", pair.0, pair.1)
}

pub(super) fn history_sentence(
    entry: &IssueHistoryEntry,
    text: &BoardTexts,
    name_of: &impl Fn(&AccountId) -> String,
    issue_label: &impl Fn(&str) -> Option<String>,
    sprint_label: &impl Fn(&str) -> Option<String>,
    version_label: &impl Fn(&str) -> Option<String>,
) -> String {
    let actor = name_of(&entry.actor);
    match entry.kind {
        IssueHistoryKind::Created => format!("{actor} {}", text.history_created),
        IssueHistoryKind::FieldChanged => {
            let field = entry.field.as_deref().unwrap_or_default();
            if field == "description" {
                return format!(
                    "{actor} {} {}",
                    text.history_changed, text.history_description
                );
            }
            // The labels of the edit form, in lowercase inside the sentence
            // (D50).
            let label = match field {
                "title" => text.title,
                "assignee" => text.assignee,
                "priority" => text.priority,
                "points" => text.points,
                "parent" => text.parent,
                "labels" => text.labels,
                "start_date" => text.start_date,
                "due_date" => text.due_date,
                "sprint" => text.sprint,
                "version" => text.version,
                "blocked_by" => text.blocked_by,
                _ => field,
            }
            .to_lowercase();
            let old = history_value(
                entry.old_value.as_deref(),
                field,
                text,
                name_of,
                issue_label,
                sprint_label,
                version_label,
            );
            let new = history_value(
                entry.new_value.as_deref(),
                field,
                text,
                name_of,
                issue_label,
                sprint_label,
                version_label,
            );
            format!("{actor} {} {label}: {old} → {new}", text.history_changed)
        }
        IssueHistoryKind::Transitioned => format!(
            "{actor} {} {} {} {}",
            text.history_transitioned,
            entry.from_status_name.as_deref().unwrap_or_default(),
            text.history_transition_to,
            entry.to_status_name.as_deref().unwrap_or_default()
        ),
        IssueHistoryKind::Commented => format!("{actor} {}", text.history_commented),
        IssueHistoryKind::Attached | IssueHistoryKind::Detached => {
            let did = match entry.kind {
                IssueHistoryKind::Attached => text.history_attached,
                _ => text.history_detached,
            };
            let name = entry.file_name.as_deref().unwrap_or_default();
            format!("{actor} {did} {name}")
        }
    }
}

fn history_value(
    value: Option<&str>,
    field: &str,
    text: &BoardTexts,
    name_of: &impl Fn(&AccountId) -> String,
    issue_label: &impl Fn(&str) -> Option<String>,
    sprint_label: &impl Fn(&str) -> Option<String>,
    version_label: &impl Fn(&str) -> Option<String>,
) -> String {
    let Some(value) = value else {
        return text.history_empty.to_owned();
    };
    match field {
        "assignee" => {
            let account = AccountId(value.to_owned());
            let name = name_of(&account);
            if name == value {
                text.unknown_account.to_owned()
            } else {
                name
            }
        }
        // From the given texts, not the store's: the sentence is pure.
        "priority" => Priority::parse(value)
            .and_then(|priority| Priority::ALL.iter().position(|known| *known == priority))
            .map(|index| text.priorities[index].to_owned())
            .unwrap_or_else(|| value.to_owned()),
        "parent" => issue_label(value).unwrap_or_else(|| text.history_unknown_parent.to_owned()),
        // Each by its key and title, or an ellipsis once deleted (E4-9).
        "blocked_by" => value
            .split(", ")
            .map(|id| issue_label(id).unwrap_or_else(|| "…".to_owned()))
            .collect::<Vec<_>>()
            .join(", "),
        // By its name, «Sprint cerrado» if the list read does not have it
        // (D52, D55), or an ellipsis while the list is unknown.
        "sprint" => sprint_label(value).unwrap_or_else(|| "…".to_owned()),
        // By its name, or an ellipsis while the list is unknown (E7-1).
        "version" => version_label(value).unwrap_or_else(|| "…".to_owned()),
        _ => value.to_owned(),
    }
}

/// The text for a sprint an issue is in (E6-2, D55): its name, «Sprint
/// cerrado» when the list read does not have it, or nothing while the list
/// is unknown, so an open sprint is never called closed.
pub(super) fn sprint_text(label: SprintLabel<'_>, text: &BoardTexts) -> Option<String> {
    match label {
        SprintLabel::Listed(name) => Some(name.to_owned()),
        SprintLabel::Closed => Some(text.closed_sprint.to_owned()),
        SprintLabel::Unknown => None,
    }
}

/// The name of a version an issue is in (E7-1, D84), or an ellipsis while
/// the list read does not have it.
pub(super) fn version_text(page: &ProjectPage, id: &str) -> String {
    page.versions()
        .find(id)
        .map_or_else(|| "…".to_owned(), |version| version.name.clone())
}

/// A drag of a column on its way.
#[derive(Debug, Clone, PartialEq)]
struct Drag {
    status: StatusId,
    pointer: i32,
    /// The edges that may scroll the board.
    edges: EdgeScroll,
    /// Where it would land: before this column, or at the end (`None`).
    before: Option<StatusId>,
}

/// The state of a drag shared by the columns of one board.
#[derive(Clone, Copy)]
struct Dragging {
    drag: RwSignal<Option<Drag>>,
    /// A finger holding a handle, waiting for [`HOLD`].
    hold: StoredValue<Option<TimeoutHandle>>,
    /// Where that finger is now, where the drag starts once it holds.
    held_at: StoredValue<f64>,
}

impl Dragging {
    fn new() -> Self {
        Self {
            drag: RwSignal::new(None),
            hold: StoredValue::new(None),
            held_at: StoredValue::new(0.0),
        }
    }

    fn cancel_hold(self) {
        if let Some(handle) = self.hold.try_update_value(Option::take).flatten() {
            handle.clear();
        }
    }

    fn start(self, status: StatusId, pointer: i32, start_x: f64, handle: &web_sys::Element) {
        let _ = handle.set_pointer_capture(pointer);
        self.drag.set(Some(Drag {
            before: Some(status.clone()),
            status,
            pointer,
            edges: EdgeScroll::new(start_x),
        }));
    }

    fn end(self, drop: bool) {
        self.cancel_hold();
        let Some(drag) = self.drag.get_untracked() else {
            return;
        };
        self.drag.set(None);
        if drop {
            store().send(Msg::ColumnDropped {
                status: drag.status,
                before: drag.before,
            });
        }
    }

    /// Follows the pointer: where the column would land, and the board
    /// scrolls when the pointer nears one of its edges.
    fn follow(self, x: f64) {
        let Some(mut drag) = self.drag.get_untracked() else {
            return;
        };
        let Some(board) = document().query_selector(".kanban").ok().flatten() else {
            return;
        };
        let edges = drag.edges;
        scroll_near_edges(&board, x, &mut drag.edges);
        let before = elements(&board, ".kcol[data-status]")
            .find(|column| {
                let rect = column.get_bounding_client_rect();
                x < rect.left() + rect.width() / 2.0
            })
            .and_then(|column| column.get_attribute("data-status"))
            .map(StatusId);
        if drag.before != before || drag.edges != edges {
            drag.before = before;
            self.drag.set(Some(drag));
        }
    }
}

/// Scrolls the board sideways while a drag nears one of its edges (D39),
/// once that edge is armed (D58).
fn scroll_near_edges(board: &web_sys::Element, x: f64, edges: &mut EdgeScroll) {
    let bounds = board.get_bounding_client_rect();
    let step = edges.scroll(x, bounds.left(), bounds.right());
    if step != 0.0 {
        board.scroll_by_with_x_and_y(step, 0.0);
    }
}

/// The elements inside `parent` that match `selector`, in document order.
pub(super) fn elements(
    parent: &web_sys::Element,
    selector: &str,
) -> impl Iterator<Item = web_sys::Element> {
    let found = parent.query_selector_all(selector).ok();
    let length = found.as_ref().map_or(0, web_sys::NodeList::length);
    (0..length).filter_map(move |index| {
        found
            .as_ref()
            .and_then(|list| list.item(index))
            .and_then(|node| node.dyn_into::<web_sys::Element>().ok())
    })
}

/// How far a mouse or a pen moves, pressed on a card, before the card lifts
/// (D54): a click without that move still opens the panel.
pub(super) const SLOP: f64 = 5.0;

/// How far a finger may wander while it holds a card, before [`HOLD`], and
/// still lift it; further, the board scrolls instead.
pub(super) const TOUCH_SLOP: f64 = 10.0;

/// Where a dragged card would land (D54): the column and the gap among its
/// cards without the dragged one (0 is above the first), and the card right
/// below that gap, if any, to draw the gap.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CardTarget {
    status: StatusId,
    gap: usize,
    below: Option<IssueId>,
}

/// A drag of a card on its way. Without a target, the pointer is over no
/// column that takes it, and letting go puts it back.
#[derive(Debug, Clone, PartialEq)]
struct CardDrag {
    issue: IssueId,
    pointer: i32,
    /// The edges that may scroll the board.
    edges: EdgeScroll,
    target: Option<CardTarget>,
}

/// A card pressed that has not lifted yet: a mouse or a pen until it moves
/// [`SLOP`], a finger until it holds [`HOLD`].
#[derive(Debug, Clone)]
struct Press {
    issue: IssueId,
    pointer: i32,
    x: f64,
    y: f64,
    /// Where the pointer is now: a finger may wander a little while it
    /// holds, and the drag starts where it is when it lifts (D58).
    now: (f64, f64),
    touch: bool,
}

/// The state of a drag of a card, shared by the cards of one board (E5-4,
/// D54). Only signals are read inside the event handlers, untracked.
#[derive(Clone, Copy)]
struct CardDragging {
    /// Taken once: the timer of [`HOLD`] and the listener of Escape run
    /// outside the components, where the context is out of reach.
    store: Store,
    drag: RwSignal<Option<CardDrag>>,
    press: StoredValue<Option<Press>>,
    /// A finger holding a card, waiting for [`HOLD`].
    hold: StoredValue<Option<TimeoutHandle>>,
    /// The click that follows a drag is not a click: it opens no panel.
    swallow_click: StoredValue<bool>,
}

impl CardDragging {
    fn new() -> Self {
        Self {
            store: store(),
            drag: RwSignal::new(None),
            press: StoredValue::new(None),
            hold: StoredValue::new(None),
            swallow_click: StoredValue::new(false),
        }
    }

    // The `try_` reads and writes: a card leaving the board may end a drag
    // while the board itself is being taken down.

    /// Whether `issue` is pressed or dragged.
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

    /// A pointer pressed on a card: it lifts once it moves (a mouse, a pen)
    /// or once it holds still (a finger). Nothing is prevented here, so a
    /// finger still scrolls the board and a click still focuses the card.
    fn pressed(self, ev: &ev::PointerEvent, issue: IssueId) {
        self.forget_press();
        self.swallow_click.set_value(false);
        if ev.button() != 0
            || self.drag.with_untracked(Option::is_some)
            || !self.store.peek_project(|page| page.can_drag_cards())
        {
            return;
        }
        let Some(card) = ev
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
            now: (f64::from(ev.client_x()), f64::from(ev.client_y())),
            touch: ev.pointer_type() == "touch",
        };
        let touch = press.touch;
        self.press.set_value(Some(press));
        // A mouse or a pen is followed from the start, so a press that
        // leaves the card before it lifts still ends where it is let go;
        // a finger already is, by the browser.
        if !touch {
            let _ = card.set_pointer_capture(ev.pointer_id());
        }
        if touch {
            let timer = set_timeout_with_handle(
                move || {
                    self.hold.set_value(None);
                    let Some(press) = self.press.try_update_value(Option::take).flatten() else {
                        return;
                    };
                    if self.store.peek_project(|page| page.can_drag_cards()) {
                        let (x, y) = press.now;
                        self.start(press.issue, press.pointer, &card, x, y);
                    }
                },
                HOLD,
            )
            .ok();
            self.hold.set_value(timer);
        }
    }

    fn moved(self, ev: &ev::PointerEvent) {
        let pointer = ev.pointer_id();
        let (x, y) = (f64::from(ev.client_x()), f64::from(ev.client_y()));
        if self
            .drag
            .with_untracked(|drag| drag.as_ref().is_some_and(|drag| drag.pointer == pointer))
        {
            ev.prevent_default();
            self.follow(x, y);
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
            // The finger moved before the hold: the board scrolls.
            if distance > TOUCH_SLOP {
                self.forget_press();
            } else {
                self.press.update_value(|held| {
                    if let Some(held) = held {
                        held.now = (x, y);
                    }
                });
            }
        } else if distance >= SLOP {
            self.forget_press();
            let Some(card) = ev
                .current_target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            ev.prevent_default();
            self.start(press.issue, pointer, &card, x, y);
        }
    }

    fn start(self, issue: IssueId, pointer: i32, card: &web_sys::Element, x: f64, y: f64) {
        let _ = card.set_pointer_capture(pointer);
        self.swallow_click.set_value(true);
        if self
            .store
            .peek_project(|page| page.board().menu().is_some())
        {
            self.store.send(Msg::ColumnMenuClosed);
        }
        self.drag.set(Some(CardDrag {
            issue,
            pointer,
            edges: EdgeScroll::new(x),
            target: None,
        }));
        self.follow(x, y);
    }

    /// The pointer let go: the card drops where its gap is, if any.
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

    /// Ends the drag: drops the card where its gap is, or puts it back
    /// (Escape, a pointer cancelled, a column that does not take it).
    fn end(self, drop: bool) {
        self.forget_press();
        let Some(drag) = self.drag.try_get_untracked().flatten() else {
            return;
        };
        self.drag.try_set(None);
        let selector = format!(".card[data-issue=\"{}\"]", drag.issue.0);
        if let Some(card) = document().query_selector(&selector).ok().flatten()
            && card.has_pointer_capture(drag.pointer)
        {
            let _ = card.release_pointer_capture(drag.pointer);
        }
        if let (true, Some(target)) = (drop, drag.target) {
            self.store.send(Msg::CardDropped {
                issue: drag.issue,
                to: target.status,
                gap: target.gap,
            });
        }
    }

    /// Follows the pointer: the column under it and the gap among its cards
    /// it is nearest to, and the board scrolls near its edges.
    fn follow(self, x: f64, y: f64) {
        let Some(mut drag) = self.drag.get_untracked() else {
            return;
        };
        let Some(board) = document().query_selector(".kanban").ok().flatten() else {
            return;
        };
        let edges = drag.edges;
        scroll_near_edges(&board, x, &mut drag.edges);
        let target = card_target(self.store, &board, &drag.issue, x, y);
        if drag.target != target || drag.edges != edges {
            drag.target = target;
            self.drag.set(Some(drag));
        }
    }
}

/// Where a card dragged to (`x`, `y`) would land: the column under the
/// pointer, if it takes cards, and the gap whose cards' middles it lies
/// between, counted without the dragged card.
fn card_target(
    store: Store,
    board: &web_sys::Element,
    issue: &IssueId,
    x: f64,
    y: f64,
) -> Option<CardTarget> {
    let column = elements(board, ".kcol[data-status]").find(|column| {
        let rect = column.get_bounding_client_rect();
        x >= rect.left() && x <= rect.right()
    })?;
    let status = StatusId(column.get_attribute("data-status")?);
    if !store.peek_project(|page| page.board().can_drop_in(&status)) {
        return None;
    }
    let mut gap = 0;
    let mut below = None;
    for card in elements(&column, ".card[data-issue]") {
        let Some(id) = card.get_attribute("data-issue") else {
            continue;
        };
        if id == issue.0 {
            continue;
        }
        let rect = card.get_bounding_client_rect();
        if y < rect.top() + rect.height() / 2.0 {
            below = Some(IssueId(id));
            break;
        }
        gap += 1;
    }
    Some(CardTarget { status, gap, below })
}

/// Scrolls the board until `selector` is in view, without moving the page
/// up or down (D39).
fn bring_into_view(selector: &'static str) {
    request_animation_frame(move || {
        if let Some(element) = document().query_selector(selector).ok().flatten() {
            let options = web_sys::ScrollIntoViewOptions::new();
            options.set_block(web_sys::ScrollLogicalPosition::Nearest);
            options.set_inline(web_sys::ScrollLogicalPosition::Nearest);
            element.scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
}

/// What the last card dropped on the board, or row dropped in the backlog
/// view, answered (E5-4, D54; E6-4, D57). The issues are read again by
/// themselves; if that read fails, its own notice offers «Volver a
/// intentar».
pub(super) fn card_move_notice() -> Option<impl IntoView> {
    store()
        .project(|page| page.board().card_move_notice())
        .map(|notice| match notice {
            CardMoveNotice::ChangedMeanwhile => card_box(move || bt().card_changed_meanwhile),
            CardMoveNotice::StatusGone => card_box(move || bt().card_status_gone),
            CardMoveNotice::RankExhausted => card_box(move || bt().card_rank_exhausted),
            CardMoveNotice::Unreachable => card_box(move || bt().card_unreachable),
            CardMoveNotice::OutcomeUnknown => card_box(move || bt().card_outcome_unknown),
            CardMoveNotice::NotAllowed => card_box(move || bt().card_not_allowed),
            CardMoveNotice::IssueGone => card_box(move || bt().card_issue_gone),
            CardMoveNotice::Failed(failure) => view! {
                <div class="card-notice">
                    <FailureNotice failure=failure/>
                </div>
            }
            .into_any(),
        })
}

/// The notice under a card or a row that was dropped (E5-4, E6-4).
pub(super) fn card_box(notice: impl Fn() -> Notice + Copy + Send + Sync + 'static) -> AnyView {
    view! {
        <div class="card-notice">
            <NoticeBox notice=notice dot="dot signal"/>
        </div>
    }
    .into_any()
}

/// The notice of the board above it (D39, D42, D44): the workflow being
/// prepared, a change refused or without an answer, with «Volver a
/// intentar» when pressing it would read the board again. The backlog view
/// shows it too, since it reads the same board (E6-4, D57).
pub(super) fn board_notice() -> Option<impl IntoView> {
    let store = store();
    let t = move || store.texts();
    let notice = store.project(|page| page.board().notice())?;
    // Only while pressing it would read the board again, never while that
    // read is on its way or once it arrived.
    let can_retry = store.project(|page| page.board().can_retry());
    Some(match notice {
            BoardNotice::Preparing { gave_up } => view! {
                <div class="notice-row">
                    <NoticeBox notice=move || bt().preparing dot="dot ro"/>
                    {gave_up.then(|| view! {
                        <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                            {move || bt().try_again}
                        </button>
                    })}
                </div>
            }
            .into_any(),
            BoardNotice::GroupLeftEmpty(group) => view! {
                <TextNotice
                    title=move || {
                        let (before, after, _) = bt().group_left_empty;
                        format!("{before}{}{after}", bt().group(group))
                    }
                    detail=move || bt().group_left_empty.2.to_owned()
                    dot="dot signal"/>
            }
            .into_any(),
            BoardNotice::NewDefaultDone => {
                let name = move || {
                    store.project(|page| {
                        let board = page.board();
                        board
                            .statuses()
                            .iter()
                            .find(|column| board.is_default_done(&column.id))
                            .map(|column| column.name.clone())
                            .unwrap_or_default()
                    })
                };
                view! {
                    <TextNotice
                        title=move || {
                            let (before, after, _) = bt().new_default_done;
                            format!("{before}{}{after}", name())
                        }
                        detail=move || bt().new_default_done.2.to_owned()
                        dot="dot ro"/>
                }
                .into_any()
            }
            // If reading the board again failed too, the press reads it once more.
            BoardNotice::ChangedMeanwhile => view! {
                <div class="notice-row">
                    <NoticeBox notice=move || bt().changed_meanwhile dot="dot signal"/>
                    {can_retry.then(|| view! {
                        <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                            {move || t().retry}
                        </button>
                    })}
                </div>
            }
            .into_any(),
            BoardNotice::NotAllowed => {
                view! { <NoticeBox notice=move || t().not_allowed dot="dot signal"/> }.into_any()
            }
            // The board is read again after these; if that read fails, the
            // press reads it once more, as with a change meanwhile.
            BoardNotice::HasIssues | BoardNotice::Retiring | BoardNotice::UnknownColumn => view! {
                <div class="notice-row">
                    <NoticeBox
                        notice=move || match notice {
                            BoardNotice::HasIssues => bt().has_issues,
                            BoardNotice::Retiring => bt().retiring_notice,
                            _ => bt().unknown_column,
                        }
                        dot="dot signal"/>
                    {can_retry.then(|| view! {
                        <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                            {move || t().retry}
                        </button>
                    })}
                </div>
            }
            .into_any(),
            // The press only reads the board again; it never re-sends the change.
            BoardNotice::Unreachable | BoardNotice::Failed(_) => view! {
                <div class="notice-row">
                    {match notice {
                        BoardNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
                        _ => view! { <NoticeBox notice=move || t().unexpected dot="dot signal"/> }.into_any(),
                    }}
                    {can_retry.then(|| view! {
                        <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                            {move || t().retry}
                        </button>
                    })}
                </div>
            }
            .into_any(),
        })
}

#[component]
pub fn BoardTab() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let state = Memo::new(move |_| {
        store.project(|page| match page.board().workflow() {
            Loadable::Loading => 0,
            Loadable::Failed => 1,
            Loadable::Loaded(_) => 2,
        })
    });
    let writes = Memo::new(move |_| store.project(|page| page.writes()));
    let writes = move || writes.get();
    let configures = Memo::new(move |_| store.project(|page| page.configures()));
    let configures = move || configures.get();
    let saving = Memo::new(move |_| store.project(|page| page.board().is_saving()));
    let saving = move || saving.get();
    let creating = Memo::new(move |_| store.project(|page| page.board().creating().is_some()));
    let creating = move || creating.get();
    let panel = Memo::new(move |_| store.project(|page| page.board().panel().is_some()));
    let panel = move || panel.get();
    // The issue just created, and the issues that could not be loaded (D44).
    let issues_notice = move || {
        let created = store.project(|page| page.board().created().map(str::to_owned));
        let failed = store.project(|page| page.board().issues_failed());
        view! {
            {created.map(|key| view! {
                <TextNotice
                    title=move || around(bt().issue_created, &key)
                    detail=|| String::new()
                    dot="dot ro"/>
            })}
            {failed.then(|| view! {
                <div class="notice-row">
                    <NoticeBox notice=move || bt().issues_failed dot="dot signal"/>
                    <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryIssuesPressed)>
                        {move || bt().try_again}
                    </button>
                </div>
            })}
        }
    };
    let body = move || {
        match state.get() {
        0 => view! { <p class="loading" aria-busy="true">{move || bt().loading}</p> }.into_any(),
        1 => view! {
            <div class="failed">
                <NoticeBox notice=move || bt().failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>{move || t().retry}</button>
            </div>
        }
        .into_any(),
        _ => view! { <Columns/> }.into_any(),
    }
    };
    view! {
        <div class="board-tools">
            <div class="groups" role="list" aria-label=move || bt().groups_label>
                {GROUPS.into_iter().map(|group| view! {
                    <span role="listitem"><i class=texts::group_mark(group) aria-hidden="true"></i>{move || bt().group(group)}</span>
                }).collect_view()}
            </div>
            <BoardModeLine/>
        </div>
        <BoardScopeChoice/>
        {move || writes().then(|| view! {
            <div class="board-actions">
                {move || configures().then(|| view! {
                    <button class="btn second" type="button" id="board-columns"
                        aria-haspopup="dialog" disabled=saving
                        on:click=move |_| store.send(Msg::BoardColumnsPressed)>
                        {move || bt().board_columns}
                    </button>
                })}
                <button class="btn go" type="button" on:click=move |_| store.send(Msg::NewIssuePressed)>
                    <PlusIcon/>{move || bt().new_issue}
                </button>
            </div>
        })}
        <div class="status" role="status">{board_notice}{card_move_notice}{issues_notice}</div>
        {body}
        <RemoveColumnDialog/>
        <BoardColumnsDialog/>
        <BoardModeDialog/>
        {move || creating().then(|| view! { <NewIssueDialog/> })}
        {move || panel().then(|| view! { <IssuePanelDialog/> })}
    }
}

/// How the board works, and «Cambiar» for whoever configures it (E5-3,
/// D100).
#[component]
fn BoardModeLine() -> impl IntoView {
    let store = store();
    let mode = Memo::new(move |_| store.project(|page| page.board_mode()));
    // Nothing to change until the board says how it works.
    let changes = Memo::new(move |_| {
        store.project(|page| page.configures() && page.board().mode().is_some())
    });
    let saving = Memo::new(move |_| store.project(|page| page.board().is_saving()));
    let words = move || match mode.get() {
        Some(BoardMode::Kanban) => bt().mode_continuous,
        _ => bt().mode,
    };
    view! {
        <p class="mode">
            {move || words().0}<b>{move || words().1}</b>{move || words().2}
            // A space, not a margin: the button may start a line.
            {move || changes.get().then(|| view! {
                " "
                <button class="link-act" type="button" aria-haspopup="dialog" id="board-mode"
                    aria-label=move || bt().change_mode_label
                    disabled=move || saving.get()
                    on:click=move |_| store.send(Msg::BoardModePressed)>
                    {move || bt().change_mode}
                </button>
            })}
        </p>
    }
}

/// The dialog that changes how the board works (E5-3, D100). With active
/// sprints it only says which ones to close first.
#[component]
fn BoardModeDialog() -> impl IntoView {
    let store = store();
    // Only opening and closing draw the dialog again.
    let to = Memo::new(move |_| {
        store.project(|page| page.board().changing_mode().map(|changing| changing.to()))
    });
    let blocking = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .blocking_sprints()
                .map(|names| names.into_iter().map(str::to_owned).collect::<Vec<_>>())
        })
    });
    let blocked = Memo::new(move |_| blocking.with(Option::is_some));
    let sending = move || {
        store.project(|page| {
            page.board()
                .changing_mode()
                .is_some_and(|changing| changing.is_sending())
        })
    };
    // The button confirming leaves with the refusal: the focus goes to the
    // link that takes its place.
    Effect::new(move |_| {
        if blocked.get() {
            request_animation_frame(|| focus("#mode-sprints"));
        }
    });
    let sprints = move || {
        let project = store.project(|page| page.project().id.0.clone());
        Route::ProjectSprints(ProjectId(project))
    };
    move || {
        to.get().map(|to| {
            let continuous = to == BoardMode::Kanban;
            let title = move || match continuous {
                true => bt().to_continuous_title,
                false => bt().to_sprints_title,
            };
            let help = move || match continuous {
                true => bt().to_continuous_help,
                false => bt().to_sprints_help,
            };
            let label = move || match continuous {
                true => bt().to_continuous,
                false => bt().to_sprints,
            };
            view! {
                <Modal title_id="mode-title" help_id="mode-help">
                    <form class="confirm mode-form" novalidate on:submit=move |ev: ev::SubmitEvent| {
                        ev.prevent_default();
                        store.send(Msg::DialogConfirmed);
                    }>
                        <div class="dlg-head">
                            <div>
                                <h2 id="mode-title">{title}</h2>
                                <p id="mode-help">{help}</p>
                            </div>
                            <CloseButton/>
                        </div>
                        <div class="dlg-body" role="status">
                            {move || blocking.get().map(|names| view! {
                                <p class="lead"><b>{move || bt().mode_blocked}</b></p>
                                <ul class="mode-blocking">
                                    {names.into_iter().map(|name| view! { <li>{name}</li> }).collect_view()}
                                </ul>
                            })}
                        </div>
                        {move || if blocked.get() {
                            view! {
                                <div class="dlg-foot">
                                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::DialogClosed)>
                                        {move || store.texts().cancel}
                                    </button>
                                    <a class="btn go" id="mode-sprints" href=move || address::path(&sprints())
                                        on:click=move |ev: ev::MouseEvent| {
                                            if address::plain_click(&ev) {
                                                ev.prevent_default();
                                                store.send(Msg::Navigate(sprints()));
                                            }
                                        }>
                                        {move || bt().go_to_sprints}
                                    </a>
                                </div>
                            }
                            .into_any()
                        } else {
                            view! { <ConfirmFoot label=label sending=sending/> }.into_any()
                        }}
                    </form>
                </Modal>
            }
        })
    }
}

/// «Sprint activo» or «Todas» above the board (E6-2, D55), only while the
/// project has an active sprint: without one, the board shows every issue
/// and there is nothing to choose. With several, a button for each (E2-6).
#[component]
fn BoardScopeChoice() -> impl IntoView {
    let store = store();
    let active = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .active_sprints()
                .iter()
                .map(|sprint| (sprint.id.clone(), sprint.name.clone()))
                .collect::<Vec<_>>()
        })
    });
    // Read only on a loaded project, so the default is never shown.
    let showing_all =
        Memo::new(move |_| store.project(|page| page.board().scope() == BoardScope::All));
    let shown = Memo::new(move |_| {
        store.project(|page| page.board().active_sprint().map(|sprint| sprint.id.clone()))
    });
    move || {
        let active = active.get();
        (!active.is_empty()).then(|| {
            let sprints = active
                .into_iter()
                .map(|(id, name)| {
                    let chosen = id.clone();
                    let pressed = move || {
                        (!showing_all.get() && shown.with(|shown| shown.as_ref() == Some(&id)))
                            .to_string()
                    };
                    view! {
                        <button type="button" class="filter" aria-pressed=pressed
                            on:click=move |_| store.send(Msg::BoardSprintChosen(chosen.clone()))>
                            {move || format!("{} · {name}", bt().scope_active)}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="board-scope" role="group" aria-label=move || bt().scope_label>
                    {sprints}
                    <button type="button" class="filter"
                        aria-pressed=move || showing_all.get().to_string()
                        on:click=move |_| store.send(Msg::BoardScopeChosen(BoardScope::All))>
                        {move || bt().scope_all}
                    </button>
                </div>
            }
        })
    }
}

/// What the confirmation of a deletion says, with how many subtasks go too
/// (E2-6).
#[component]
fn DeleteConfirmation() -> impl IntoView {
    let store = store();
    let subtasks = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .panel()
                .map_or(0, |panel| panel.doomed_subtasks())
        })
    });
    let detail = move || match subtasks.get() {
        0 => bt().delete_confirm.detail.to_owned(),
        1 => bt().delete_confirm_one_subtask.to_owned(),
        count => bt()
            .delete_confirm_subtasks
            .replace("{n}", &count.to_string()),
    };
    view! {
        <div class="notice" role="alert">
            <i class="dot signal"></i>
            <span><b>{move || bt().delete_confirm.title}</b>{detail}</span>
        </div>
    }
}

#[component]
fn Columns() -> impl IntoView {
    let store = store();
    let dragging = Dragging::new();
    let cards = CardDragging::new();
    // Escape puts a dragged card back, wherever the focus is (D54).
    let escape = window_event_listener(ev::keydown, move |ev: ev::KeyboardEvent| {
        if ev.key() == "Escape" && cards.is_busy() {
            ev.prevent_default();
            cards.end(false);
        }
    });
    on_cleanup(move || {
        escape.remove();
        cards.end(false);
    });
    let writes = Memo::new(move |_| store.project(|page| page.writes()));
    let configures = Memo::new(move |_| store.project(|page| page.configures()));
    let configures = move || configures.get();
    // Only a change of the columns draws them again: a column keeps its
    // element (and a drag its pointer) while anything else changes.
    let columns = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .columns()
                .iter()
                .map(|column| ShownColumn {
                    name: column.name().to_owned(),
                    statuses: column.statuses().iter().map(|s| (*s).clone()).collect(),
                })
                .collect::<Vec<_>>()
        })
    });
    let menu_open = Memo::new(move |_| store.project(|page| page.board().menu().is_some()));
    let menu_open = move || menu_open.get();
    // Opening the form of the last column brings it into view and to the
    // keyboard.
    let adding = Memo::new(move |_| store.project(|page| page.board().adding().is_some()));
    Effect::new(move |was: Option<bool>| {
        let now = adding.get();
        if now && was != Some(true) {
            bring_into_view(".kcol.add");
            request_animation_frame(|| focus("#new-status"));
        }
        now
    });
    let drop_at_end = move || {
        dragging
            .drag
            .with(|drag| drag.as_ref().is_some_and(|drag| drag.before.is_none()))
    };
    view! {
        // A click anywhere else closes the menu of a column.
        {move || menu_open().then(|| view! {
            <div class="menu-scrim" on:click=move |_| store.send(Msg::ColumnMenuClosed)></div>
        })}
        // How to move a card without a pointer, read with every card.
        {move || writes.get().then(|| view! {
            <p class="sr-only" id="card-help">{move || bt().card_help}</p>
        })}
        <div class="kanban" role="list" aria-label=move || bt().columns_label
            class:dragging=move || dragging.drag.with(Option::is_some) || cards.drag.with(Option::is_some)>
            <For
                each=move || columns.get()
                key=|column| {
                    let statuses: Vec<_> = column
                        .statuses
                        .iter()
                        .map(|s| (s.id.clone(), s.name.clone(), s.group, s.retiring))
                        .collect();
                    (column.name.clone(), statuses)
                }
                children=move |column| view! { <Column column=column dragging=dragging cards=cards/> }
            />
            {move || configures().then(|| view! { <AddColumn end=drop_at_end/> })}
        </div>
    }
}

/// What a column of the board shows (E5-5, D98).
#[derive(Debug, Clone, PartialEq)]
struct ShownColumn {
    name: String,
    /// Never empty: `Board::columns` leaves out a column without statuses.
    statuses: Vec<BoardStatus>,
}

#[component]
fn Column(column: ShownColumn, dragging: Dragging, cards: CardDragging) -> impl IntoView {
    let store = store();
    let ShownColumn { name, statuses } = column;
    // A column is addressed by its first status, which also marks it (D98).
    let Some(first) = statuses.first() else {
        return ().into_any();
    };
    let id = first.id.clone();
    let group = first.group;
    let joined = statuses.len() > 1;
    let all_statuses = statuses
        .iter()
        .map(|status| status.id.0.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    // Being removed, all of it (D42): part of the key, so the column is
    // drawn again when it changes.
    let retiring = statuses.iter().all(|status| status.retiring);
    // How many issues the column has (D44).
    let count = {
        let id = id.clone();
        let memo = Memo::new(move |_| store.project(|page| page.board().issues_in(&id).len()));
        move || memo.get()
    };
    // Its limit, and whether the cards it shows are over it (E5-2, D99).
    let limit = {
        let id = id.clone();
        let memo = Memo::new(move |_| {
            store.project(|page| {
                page.board().column(&id).and_then(|column| {
                    let shown = page.board().issues_in(&id).len();
                    Some((column.limit()?, column.is_over(shown)))
                })
            })
        });
        move || memo.get()
    };
    let over = move || limit().is_some_and(|(_, over)| over);
    // Memos: the header is drawn again only when what it shows changes,
    // never on a keystroke (the field would lose the focus).
    let configures = Memo::new(move |_| store.project(|page| page.configures()));
    let configures = move || configures.get();
    let is_default = {
        let ids: Vec<StatusId> = statuses.iter().map(|status| status.id.clone()).collect();
        let memo = Memo::new(move |_| {
            store.project(|page| ids.iter().any(|id| page.board().is_default_done(id)))
        });
        move || memo.get()
    };
    // The status of this column whose name is being edited, if any.
    let renamed = {
        let statuses: Vec<(StatusId, String)> = statuses
            .iter()
            .map(|status| (status.id.clone(), status.name.clone()))
            .collect();
        let memo = Memo::new(move |_| {
            store.project(|page| {
                let renaming = page.board().renaming()?.status().clone();
                statuses.iter().find(|(id, _)| *id == renaming).cloned()
            })
        });
        move || memo.get()
    };
    let renaming = move || renamed().is_some();
    let menu_open = {
        let id = id.clone();
        let memo = Memo::new(move |_| {
            store.project(|page| {
                let board = page.board();
                board
                    .menu()
                    .and_then(|menu| board.column(menu))
                    .is_some_and(|column| *column.id() == id)
            })
        });
        move || memo.get()
    };
    // The status of the menu shown, in a column of several.
    let status_menu = {
        let memo = Memo::new(move |_| store.project(|page| page.board().status_menu().cloned()));
        move || memo.get()
    };
    let lifted = {
        let id = id.clone();
        move || {
            dragging
                .drag
                .with(|drag| drag.as_ref().is_some_and(|drag| drag.status == id))
        }
    };
    let drop_before = {
        let id = id.clone();
        move || {
            dragging.drag.with(|drag| {
                drag.as_ref()
                    .is_some_and(|drag| drag.before.as_ref() == Some(&id) && drag.status != id)
            })
        }
    };
    let header = {
        let id = id.clone();
        let name = name.clone();
        move || {
            if let Some((_, name)) = renamed() {
                return view! { <RenameHeader name=name/> }.into_any();
            }
            let grip = {
                let id = id.clone();
                let name = name.clone();
                // A column being removed keeps its place: no handle (D42).
                (configures() && !retiring)
                    .then(move || view! { <Grip status=id name=name dragging=dragging/> })
            };
            let more = {
                let id = id.clone();
                let name = name.clone();
                configures().then(move || {
                    let open = menu_open;
                    view! {
                        <button class="more" type="button" aria-haspopup="menu"
                            aria-expanded=move || open().to_string()
                            aria-controls="column-menu"
                            aria-label={
                                let name = name.clone();
                                move || around(bt().options_of, &name)
                            }
                            on:click=move |_| {
                                if menu_open() {
                                    store.send(Msg::ColumnMenuClosed);
                                } else {
                                    store.send(Msg::ColumnMenuOpened(id.clone()));
                                    focus_first_item("#column-menu");
                                }
                            }>
                            <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
                                <circle cx="3.5" cy="8" r="1.4"/><circle cx="8" cy="8" r="1.4"/><circle cx="12.5" cy="8" r="1.4"/>
                            </svg>
                        </button>
                    }
                })
            };
            view! {
                <div class="kcol-title">
                    {grip}
                    <i class=texts::group_mark(group) role="img" aria-label=move || around(bt().group_of, bt().group(group))></i>
                    <h3>{name.clone()}</h3>
                    <span class="n" class:over=over aria-label=move || {
                        let (before, after) = bt().issue_count;
                        let shown = format!("{before}{}{after}", count());
                        match limit() {
                            Some((limit, _)) => format!("{shown}{}{limit}", bt().of_limit),
                            None => shown,
                        }
                    }>
                        {move || match limit() {
                            Some((limit, _)) => format!("{} / {limit}", count()),
                            None => count().to_string(),
                        }}
                    </span>
                    {move || over().then(|| view! {
                        <span class="sr-only over-limit">{move || bt().over_limit}</span>
                    })}
                    {more}
                </div>
                {move || is_default().then(|| view! {
                    <div class="kcol-meta"><span class="tag"><CheckIcon/>{move || bt().default_done}</span></div>
                })}
                {retiring.then(|| view! {
                    <div class="kcol-meta"><span class="tag retiring">{move || bt().retiring}</span></div>
                })}
            }
            .into_any()
        }
    };
    let menu = {
        let id = id.clone();
        let name = name.clone();
        let statuses = statuses.clone();
        move || {
            menu_open().then(|| {
                // In a column of several, the menu of one of its statuses is
                // the one a column of that status alone has.
                let chosen = if joined {
                    let chosen = status_menu();
                    statuses
                        .iter()
                        .find(|status| Some(&status.id) == chosen.as_ref())
                } else {
                    statuses.first()
                };
                let Some(status) = chosen else {
                    return view! {
                        <JoinedMenu column=id.clone() name=name.clone() statuses=statuses.clone()/>
                    }
                    .into_any();
                };
                let (id, name) = (status.id.clone(), status.name.clone());
                if status.retiring {
                    view! { <RetiringMenu status=id name=name/> }.into_any()
                } else {
                    view! {
                        <ColumnMenu status=id name=name group=status.group joined=joined/>
                    }
                    .into_any()
                }
            })
        }
    };
    // The cards of the column: its issues by rank, then by number (D44,
    // D54). A memo and a list with keys, so that a card keeps its element
    // (and a press or a drag its pointer) while anything else changes,
    // other cards of its column included (D39).
    let card_list = {
        let id = id.clone();
        Memo::new(move |_| {
            store.project(|page| {
                let board = page.board();
                // The sprint of each card (E6-2, D55): its name, «Sprint
                // cerrado» for one no longer listed, or none in the backlog.
                let issues: Vec<Card> = board
                    .issues_in(&id)
                    .into_iter()
                    .map(|issue| {
                        let status = board.card_status(issue).map(|status| status.name.clone());
                        let sprint = page
                            .shown_sprint_of(issue)
                            .and_then(|sprint| sprint_text(page.sprint_label(sprint), bt()));
                        Card {
                            issue: issue.clone(),
                            parent: board.parent_key(issue).map(str::to_owned),
                            sprint,
                            status,
                            waits_for: board
                                .waits_for(issue)
                                .into_iter()
                                .map(|blocker| blocker.key.clone())
                                .collect(),
                        }
                    })
                    .collect();
                (issues, page.writes())
            })
        })
    };
    let empty = move || {
        card_list
            .with(|(issues, _)| issues.is_empty())
            .then(|| view! { <div class="kcol-empty">{move || bt().no_issues}</div> })
    };
    let card_views = {
        let id = id.clone();
        view! {
            <For
                each=move || {
                    let (issues, writes) = card_list.get();
                    issues
                        .into_iter()
                        .map(move |card| (card, writes))
                        .collect::<Vec<_>>()
                }
                // What the card shows: an edit or a move changes the
                // revision, a new order only the rank (D54.7), and what it
                // waits for may be done without changing it (E4-9).
                key=|(card, writes)| {
                    (
                        card.issue.id.clone(),
                        card.issue.revision,
                        card.issue.rank.clone(),
                        card.parent.clone(),
                        card.sprint.clone(),
                        card.status.clone(),
                        card.waits_for.clone(),
                        *writes,
                    )
                }
                children=move |(card, writes)| view! {
                    <IssueCard card=card column=id.clone() writes=writes cards=cards/>
                }
            />
        }
    };
    // The gap at the end of the column, where a dragged card would land
    // below every other card (D54).
    let gap_at_end = {
        let id = id.clone();
        move || {
            cards.drag.with(|drag| {
                drag.as_ref()
                    .and_then(|drag| drag.target.as_ref())
                    .is_some_and(|target| target.status == id && target.below.is_none())
            })
        }
    };
    let label = if retiring {
        format!("{name} · {}", bt().retiring)
    } else {
        name.clone()
    };
    view! {
        <section class="kcol" role="listitem" data-status=id.0.clone()
            data-statuses=all_statuses aria-label=label
            class:retiring=retiring
            class:editing=renaming
            class:lifted=lifted
            class:drop-before=drop_before>
            <div class="kcol-head">{header}</div>
            <div class="kcol-body" class:gap-end=gap_at_end>{empty}{card_views}</div>
            {menu}
        </section>
    }
    .into_any()
}

/// The handle of a column: dragging it moves the column (D39). A mouse
/// drags at once; a finger holds it a moment first.
#[component]
fn Grip(status: StatusId, name: String, dragging: Dragging) -> impl IntoView {
    let store = store();
    let saving = Memo::new(move |_| store.project(|page| page.board().is_saving()));
    let saving = move || saving.get();
    view! {
        <button class="grip" type="button"
            aria-label={
                let name = name.clone();
                move || around(bt().move_column, &name)
            }
            aria-roledescription="drag"
            disabled=saving
            on:pointerdown=move |ev: ev::PointerEvent| {
                if ev.button() != 0 || store.peek_project(|page| page.board().is_saving()) {
                    return;
                }
                let Some(handle) = ev.current_target().and_then(|target| target.dyn_into::<web_sys::Element>().ok()) else {
                    return;
                };
                let pointer = ev.pointer_id();
                let start_x = f64::from(ev.client_x());
                dragging.held_at.set_value(start_x);
                if store.peek_project(|page| page.board().menu().is_some()) {
                    store.send(Msg::ColumnMenuClosed);
                }
                if ev.pointer_type() == "touch" {
                    let status = status.clone();
                    let timer = set_timeout_with_handle(
                        move || {
                            dragging.hold.set_value(None);
                            // Where the finger is once it held (D58).
                            let start_x = dragging.held_at.get_value();
                            dragging.start(status, pointer, start_x, &handle);
                        },
                        HOLD,
                    )
                    .ok();
                    dragging.hold.set_value(timer);
                } else {
                    ev.prevent_default();
                    dragging.start(status.clone(), pointer, start_x, &handle);
                }
            }
            on:pointermove=move |ev: ev::PointerEvent| {
                if dragging.drag.with_untracked(|drag| drag.as_ref().is_some_and(|drag| drag.pointer == ev.pointer_id())) {
                    ev.prevent_default();
                    dragging.follow(f64::from(ev.client_x()));
                } else {
                    dragging.held_at.set_value(f64::from(ev.client_x()));
                }
            }
            on:pointerup=move |_| dragging.end(true)
            on:pointercancel=move |_| dragging.end(false)
            on:keydown=move |ev: ev::KeyboardEvent| {
                // With the keyboard, the column moves from its menu.
                if ev.key() == "Escape" {
                    dragging.end(false);
                }
            }>
            <svg width="10" height="16" viewBox="0 0 10 16" fill="currentColor" aria-hidden="true">
                <circle cx="3" cy="3" r="1.3"/><circle cx="7" cy="3" r="1.3"/><circle cx="3" cy="8" r="1.3"/>
                <circle cx="7" cy="8" r="1.3"/><circle cx="3" cy="13" r="1.3"/><circle cx="7" cy="13" r="1.3"/>
            </svg>
        </button>
    }
}

#[component]
fn CheckIcon() -> impl IntoView {
    view! {
        <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <path d="m2.5 6.5 2.5 2.5 4.5-5"/>
        </svg>
    }
}

pub(super) fn menu_icon(path: &'static str) -> impl IntoView {
    view! {
        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d=path/></svg>
    }
}

/// The three groups as one choice: in the menu of a column and in the form
/// of a new one.
#[component]
fn GroupChoice(
    name: &'static str,
    chosen: impl Fn() -> StatusGroup + Copy + Send + Sync + 'static,
    choose: impl Fn(StatusGroup) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <div class="seg" role="radiogroup" aria-label=move || bt().group>
            {GROUPS.into_iter().map(|group| view! {
                <label>
                    <input type="radio" name=name checked=move || chosen() == group on:change=move |_| choose(group)/>
                    <i class=texts::group_mark(group) aria-hidden="true"></i>
                    {move || bt().group(group)}
                </label>
            }).collect_view()}
        </div>
    }
}

/// Once a column menu is closed, the focus goes back to the button that
/// opened it (the ARIA menu-button pattern). The column is found by its
/// status, since a move changes its position; the focus waits for the redraw.
fn focus_column_more(status: &StatusId) {
    let selector = format!(".kcol[data-statuses~=\"{}\"] .more", status.0);
    request_animation_frame(move || focus(&selector));
}

#[component]
fn ColumnMenu(
    status: StatusId,
    name: String,
    group: StatusGroup,
    /// The menu of a status of a column of several: it is not moved alone.
    joined: bool,
) -> impl IntoView {
    let store = store();
    let board = {
        let status = status.clone();
        move |read: fn(&ceiba_ui::screens::board::Board, &StatusId) -> bool| {
            store.peek_project(|page| read(page.board(), &status))
        }
    };
    let can_left = board(|board, status| board.can_move_left(status));
    let can_right = board(|board, status| board.can_move_right(status));
    let offers_default = board(|board, status| board.offers_default_done(status));
    let can_remove = board(|board, status| board.can_remove(status));
    let owner = StoredValue::new(status.clone());
    let send_if = move |allowed: bool, msg: Msg| {
        if allowed {
            store.send(msg);
            focus_column_more(&owner.get_value());
        }
    };
    let (rename, left, right, default, remove, regroup) = (
        status.clone(),
        status.clone(),
        status.clone(),
        status.clone(),
        status.clone(),
        StoredValue::new(status),
    );
    view! {
        <div class="menu" id="column-menu" role="menu" aria-label={
            let name = name.clone();
            move || around(bt().options_of, &name)
        }
            on:keydown=move |ev: ev::KeyboardEvent| {
                if ev.key() == "Escape" {
                    store.send(Msg::ColumnMenuClosed);
                    focus_column_more(&owner.get_value());
                    return;
                }
                menu_keys(&ev, "#column-menu");
            }>
            <button type="button" role="menuitem" on:click=move |_| {
                store.send(Msg::RenamePressed(rename.clone()));
                request_animation_frame(|| focus("#rename-input"));
            }>
                {menu_icon("M10.5 2.5l3 3L6 13H3v-3z")}{move || bt().rename}
            </button>
            <div class="menu-label">{move || bt().group}</div>
            <GroupChoice name="column-group" chosen=move || group choose=move |chosen| {
                store.send(Msg::GroupChosen(regroup.get_value(), chosen));
            }/>
            {(!joined).then(|| view! {
                <hr/>
                <button type="button" role="menuitem" aria-disabled=(!can_left).to_string()
                    on:click=move |_| send_if(can_left, Msg::MoveLeftPressed(left.clone()))>
                    {menu_icon("M10 3 5 8l5 5")}{move || bt().move_left}
                </button>
                <button type="button" role="menuitem" aria-disabled=(!can_right).to_string()
                    on:click=move |_| send_if(can_right, Msg::MoveRightPressed(right.clone()))>
                    {menu_icon("m6 3 5 5-5 5")}{move || bt().move_right}
                </button>
            })}
            {offers_default.then(|| view! {
                <hr/>
                <button type="button" role="menuitem" on:click=move |_| store.send(Msg::MakeDefaultDonePressed(default.clone()))>
                    {menu_icon("m3 8.5 3 3 7-7")}{move || bt().make_default}
                </button>
            })}
            <hr/>
            <button type="button" role="menuitem" class="danger" aria-disabled=(!can_remove).to_string()
                aria-describedby=(!can_remove).then_some("why-not-remove")
                on:click=move |_| {
                    if can_remove {
                        store.send(Msg::RemoveColumnPressed(remove.clone()));
                    }
                }>
                {menu_icon("M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.7 8.5h5.6l.7-8.5")}{move || bt().remove}
            </button>
            {(!can_remove).then(|| view! { <p class="why" id="why-not-remove">{move || bt().why_not_remove}</p> })}
        </div>
    }
}

/// The menu of a column of several statuses (E5-5, D98): moving it whole,
/// the window of the columns, and each status, which opens its own menu.
#[component]
fn JoinedMenu(column: StatusId, name: String, statuses: Vec<BoardStatus>) -> impl IntoView {
    let store = store();
    let owner = StoredValue::new(column);
    let can = move |read: fn(&ceiba_ui::screens::board::Board, &StatusId) -> bool| {
        store.peek_project(|page| read(page.board(), &owner.get_value()))
    };
    let can_left = can(|board, column| board.can_move_left(column));
    let can_right = can(|board, column| board.can_move_right(column));
    let send_if = move |allowed: bool, msg: fn(StatusId) -> Msg| {
        if allowed {
            store.send(msg(owner.get_value()));
            focus_column_more(&owner.get_value());
        }
    };
    view! {
        <div class="menu" id="column-menu" role="menu" aria-label={
            let name = name.clone();
            move || around(bt().options_of, &name)
        }
            on:keydown=move |ev: ev::KeyboardEvent| {
                if ev.key() == "Escape" {
                    store.send(Msg::ColumnMenuClosed);
                    focus_column_more(&owner.get_value());
                    return;
                }
                menu_keys(&ev, "#column-menu");
            }>
            <button type="button" role="menuitem" aria-disabled=(!can_left).to_string()
                on:click=move |_| send_if(can_left, Msg::MoveLeftPressed)>
                {menu_icon("M10 3 5 8l5 5")}{move || bt().move_left}
            </button>
            <button type="button" role="menuitem" aria-disabled=(!can_right).to_string()
                on:click=move |_| send_if(can_right, Msg::MoveRightPressed)>
                {menu_icon("m6 3 5 5-5 5")}{move || bt().move_right}
            </button>
            <button type="button" role="menuitem" on:click=move |_| {
                // The window gives the focus back to what had it, and this
                // item goes away with the menu.
                let column = owner.get_value();
                focus(&format!(".kcol[data-statuses~=\"{}\"] .more", column.0));
                store.send(Msg::BoardColumnsPressed);
            }>
                {menu_icon("M2.5 3.5h11v9h-11zM8 3.5v9")}{move || bt().configure_columns}
            </button>
            <hr/>
            <div class="menu-label">{move || bt().statuses}</div>
            {statuses.into_iter().map(|status| {
                let id = status.id;
                view! {
                    <button type="button" role="menuitem" aria-haspopup="menu" on:click=move |_| {
                        store.send(Msg::ColumnStatusMenuOpened(id.clone()));
                        focus_first_item("#column-menu");
                    }>
                        <i class=texts::group_mark(status.group) aria-hidden="true"></i>
                        {status.name}
                        {status.retiring.then(|| view! {
                            <span class="tag retiring">{move || bt().retiring}</span>
                        })}
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

/// The menu of a column being removed: only ending that removal, without a
/// modal, since removing it was already confirmed (D42).
#[component]
fn RetiringMenu(status: StatusId, name: String) -> impl IntoView {
    let store = store();
    let owner = StoredValue::new(status);
    view! {
        <div class="menu" id="column-menu" role="menu" aria-label={
            let name = name.clone();
            move || around(bt().options_of, &name)
        }
            on:keydown=move |ev: ev::KeyboardEvent| {
                if ev.key() == "Escape" {
                    store.send(Msg::ColumnMenuClosed);
                    focus_column_more(&owner.get_value());
                    return;
                }
                menu_keys(&ev, "#column-menu");
            }>
            <button type="button" role="menuitem" class="danger"
                on:click=move |_| store.send(Msg::FinishRemovalPressed(owner.get_value()))>
                {menu_icon("M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.7 8.5h5.6l.7-8.5")}{move || bt().finish_removal}
            </button>
        </div>
    }
}

fn name_error(error: StatusNameError) -> &'static str {
    match error {
        StatusNameError::Missing => bt().name_missing,
        StatusNameError::Taken => bt().name_taken,
        StatusNameError::TooLong => bt().name_too_long,
    }
}

#[component]
fn FieldError(
    error: impl Fn() -> Option<StatusNameError> + Send + Sync + 'static,
    id: &'static str,
) -> impl IntoView {
    move || {
        error().map(|error| {
            view! {
                <p class="err" id=id><i class="dot sm signal"></i>{name_error(error)}</p>
            }
        })
    }
}

#[component]
fn RenameHeader(name: String) -> impl IntoView {
    let store = store();
    let value = move || {
        store.project(|page| {
            page.board()
                .renaming()
                .map(|renaming| renaming.name().to_owned())
                .unwrap_or_default()
        })
    };
    let error = move || {
        store.project(|page| {
            page.board()
                .renaming()
                .and_then(|renaming| renaming.error())
        })
    };
    let sending = move || {
        store.project(|page| {
            page.board()
                .renaming()
                .is_some_and(|renaming| renaming.is_sending())
        })
    };
    view! {
        <form class="rename" novalidate on:submit=move |ev: ev::SubmitEvent| {
            ev.prevent_default();
            store.send(Msg::RenameSaved);
        }>
            <input class="input" id="rename-input" maxlength="40" autocomplete="off"
                aria-label={
                    let name = name.clone();
                    move || around(bt().new_name_of, &name)
                }
                aria-invalid=move || error().is_some().to_string()
                aria-describedby=move || error().map(|_| "rename-error")
                prop:value=value
                on:input=move |ev| store.send(Msg::RenameTyped(event_target_value(&ev)))
                on:keydown=move |ev: ev::KeyboardEvent| {
                    if ev.key() == "Escape" {
                        ev.prevent_default();
                        store.send(Msg::RenameCancelled);
                    }
                }/>
            <FieldError error=error id="rename-error"/>
            <div class="row">
                <button class="btn go small" type="submit" aria-disabled=move || sending().to_string()>
                    {move || sending().then(|| view! { <Spinner/> })}
                    {move || if sending() { bt().saving } else { bt().save }}
                </button>
                <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RenameCancelled)>
                    {move || store.texts().cancel}
                </button>
            </div>
        </form>
    }
}

#[component]
fn AddColumn(end: impl Fn() -> bool + Send + Sync + Copy + 'static) -> impl IntoView {
    let store = store();
    let open = Memo::new(move |_| store.project(|page| page.board().adding().is_some()));
    let open = move || open.get();
    let name = move || {
        store.project(|page| {
            page.board()
                .adding()
                .map(|form| form.name().to_owned())
                .unwrap_or_default()
        })
    };
    let group = move || {
        store
            .project(|page| page.board().adding().map(|form| form.group()))
            .unwrap_or(StatusGroup::InProgress)
    };
    let error = move || store.project(|page| page.board().adding().and_then(|form| form.error()));
    let sending =
        move || store.project(|page| page.board().adding().is_some_and(|form| form.is_sending()));
    move || {
        if !open() {
            return view! {
                <section class="kcol add" class:drop-before=end>
                    <button type="button" on:click=move |_| store.send(Msg::AddStatusPressed)>
                        <PlusIcon/>{move || bt().add_status}
                    </button>
                </section>
            }
            .into_any();
        }
        view! {
            <section class="kcol add is-open" class:drop-before=end aria-label=move || bt().new_status>
                <form novalidate on:submit=move |ev: ev::SubmitEvent| {
                    ev.prevent_default();
                    store.send(Msg::NewStatusSubmitted);
                }>
                    <label class="label" for="new-status">{move || bt().new_status}</label>
                    <input class="input" id="new-status" maxlength="40" autocomplete="off"
                        aria-invalid=move || error().is_some().to_string()
                        aria-describedby=move || error().map(|_| "new-status-error")
                        prop:value=name
                        on:input=move |ev| store.send(Msg::NewStatusNameTyped(event_target_value(&ev)))
                        on:keydown=move |ev: ev::KeyboardEvent| {
                            if ev.key() == "Escape" {
                                ev.prevent_default();
                                store.send(Msg::NewStatusCancelled);
                            }
                        }/>
                    <FieldError error=error id="new-status-error"/>
                    <GroupChoice name="new-group" chosen=group choose=move |chosen| store.send(Msg::NewStatusGroupChosen(chosen))/>
                    <div class="row">
                        <button class="btn go small" type="submit" aria-disabled=move || sending().to_string()>
                            {move || sending().then(|| view! { <Spinner/> })}
                            {move || if sending() { bt().adding } else { bt().add }}
                        </button>
                        <button class="btn second small" type="button" on:click=move |_| store.send(Msg::NewStatusCancelled)>
                            {move || store.texts().cancel}
                        </button>
                    </div>
                </form>
            </section>
        }
        .into_any()
    }
}

#[component]
fn RemoveColumnDialog() -> impl IntoView {
    let store = store();
    // And whether the status shares its column (D98): then it is not the
    // column that goes away.
    let removed = Memo::new(move |_| {
        store.project(|page| {
            let board = page.board();
            board.removing().map(|removing| {
                let shares = board.removes_from_joined_column();
                (removing.name().to_owned(), shares)
            })
        })
    });
    let sending = move || {
        store.project(|page| {
            page.board()
                .removing()
                .is_some_and(|removing| removing.is_sending())
        })
    };
    move || {
        removed.get().map(|(name, shares)| view! {
            <Modal title_id="column-title" help_id="column-help">
                <form class="confirm" novalidate on:submit=move |ev: ev::SubmitEvent| {
                    ev.prevent_default();
                    store.send(Msg::DialogConfirmed);
                }>
                    <div class="dlg-head">
                        <div>
                            <h2 id="column-title">{
                                let title = if shares { bt().remove_status_title } else { bt().remove_title };
                                around(title, &name)
                            }</h2>
                            <p id="column-help">{move || bt().remove_help}</p>
                        </div>
                        <CloseButton/>
                    </div>
                    <div class="dlg-body"><p class="lead">{
                        let lead = move || if shares { bt().remove_status_lead } else { bt().remove_lead };
                        view! { {move || lead().0}<b>{move || lead().1}</b>{move || lead().2} }
                    }</p></div>
                    <ConfirmFoot label=move || bt().remove sending=sending/>
                </form>
            </Modal>
        })
    }
}

/// The «Board columns» window (E5-5, D98): the draft of every column,
/// saved whole.
#[component]
fn BoardColumnsDialog() -> impl IntoView {
    let store = store();
    let open = Memo::new(move |_| store.project(|page| page.board().arranging().is_some()));
    move || {
        open.get().then(|| {
            view! {
                <Modal title_id="columns-title" help_id="columns-help">
                    <form class="columns-form" novalidate on:submit=move |ev: ev::SubmitEvent| {
                        ev.prevent_default();
                        store.send(Msg::BoardColumnsSaved);
                        // To the first name refused, if any.
                        request_animation_frame(|| focus(".draft [aria-invalid=\"true\"]"));
                    }>
                        <div class="dlg-head">
                            <div>
                                <h2 id="columns-title">{move || bt().columns_title}</h2>
                                <p id="columns-help">{move || bt().columns_help}</p>
                            </div>
                            <CloseButton/>
                        </div>
                        <div class="dlg-body"><DraftColumns/></div>
                        <ConfirmFoot label=move || bt().save sending=columns_sending/>
                    </form>
                </Modal>
            }
        })
    }
}

fn columns_sending() -> bool {
    store().project(|page| {
        page.board()
            .arranging()
            .is_some_and(|draft| draft.is_sending())
    })
}

/// The boxes of the draft: drawn again only when a status changes place,
/// never on a keystroke (the field would lose the focus).
#[component]
fn DraftColumns() -> impl IntoView {
    let store = store();
    let shape = Memo::new(move |_| {
        store.project(|page| {
            page.board().arranging().map_or_else(Vec::new, |draft| {
                draft
                    .columns()
                    .iter()
                    .map(|column| column.statuses().to_vec())
                    .collect::<Vec<_>>()
            })
        })
    });
    let label = move |at: usize| {
        store.project(|page| {
            page.board()
                .arranging()
                .and_then(|draft| draft.columns().get(at))
                .map(|column| column.label())
                .unwrap_or_default()
        })
    };
    let boxes_of = move |columns: Vec<Vec<DraftStatus>>| {
        let count = columns.len();
        let boxes = columns
            .into_iter()
            .enumerate()
            .map(|(at, statuses)| {
                let joined = statuses.len() > 1;
                let name_field = statuses
                    .first()
                    .filter(|_| joined)
                    .map(|first| view! { <DraftNameField at=at status=first.id.clone()/> });
                let limit_field = statuses
                    .first()
                    .map(|first| view! { <DraftLimitField at=at status=first.id.clone()/> });
                let rows = statuses
                    .into_iter()
                    .enumerate()
                    .map(|(row, status)| {
                        let id = status.id;
                        let name = status.name;
                        let select = format!("draft-column-{}", id.0);
                        let raise = format!("draft-raise-{}", id.0);
                        let moved = id.clone();
                        let selector = format!("#{select}");
                        let own_name = name.clone();
                        let options = (0..count)
                            .filter(|other| joined || *other != at)
                            .map(|other| view! {
                                <option value=other.to_string() selected=other == at>
                                    {move || label(other)}
                                </option>
                            })
                            .collect_view();
                        view! {
                            <li>
                                <span class="draft-status">{name.clone()}</span>
                                <select class="select" id=select
                                    aria-label=move || around(bt().column_of, &own_name)
                                    disabled=columns_sending
                                    on:change=move |ev| {
                                        let chosen = event_target_value(&ev);
                                        store.send(match chosen.parse() {
                                            Ok(column) => Msg::BoardColumnStatusMoved {
                                                status: moved.clone(),
                                                column,
                                            },
                                            Err(_) => Msg::BoardColumnStatusSeparated(moved.clone()),
                                        });
                                        let selector = selector.clone();
                                        request_animation_frame(move || focus(&selector));
                                    }>
                                    {options}
                                    <option value="apart" selected=!joined>{move || bt().column_apart}</option>
                                </select>
                                {(row > 0).then(|| {
                                    let raised = id.clone();
                                    let next = format!("#draft-column-{}", id.0);
                                    view! {
                                        <button class="btn second small" type="button" id=raise
                                            aria-label=move || around(bt().raise_status, &name)
                                            disabled=columns_sending
                                            on:click=move |_| {
                                                store.send(Msg::BoardColumnStatusRaised(raised.clone()));
                                                let next = next.clone();
                                                request_animation_frame(move || focus(&next));
                                            }>
                                            {move || bt().raise}
                                        </button>
                                    }
                                })}
                            </li>
                        }
                    })
                    .collect_view();
                view! {
                    <li class="draft-column">
                        {name_field}
                        <ul>{rows}</ul>
                        {limit_field}
                    </li>
                }
            })
            .collect_view();
        view! { <ol class="draft">{boxes}</ol> }
    };
    // Made anew each time a status changes place: a `<select>` kept for
    // another status would still show what was chosen in it by hand.
    view! {
        <For each=move || [shape.get()] key=|columns| placed_ids(columns) children=boxes_of/>
    }
}

/// Which statuses are in each column of the draft.
fn placed_ids(columns: &[Vec<DraftStatus>]) -> Vec<Vec<String>> {
    columns
        .iter()
        .map(|statuses| statuses.iter().map(|status| status.id.0.clone()).collect())
        .collect()
}

/// The name of a column of several statuses, with what is wrong under it.
#[component]
fn DraftNameField(at: usize, status: StatusId) -> impl IntoView {
    let store = store();
    let value = move || {
        store.project(|page| {
            page.board()
                .arranging()
                .and_then(|draft| draft.columns().get(at))
                .map(|column| column.name().to_owned())
                .unwrap_or_default()
        })
    };
    let error = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .arranging()
                .and_then(|draft| draft.columns().get(at))
                .and_then(|column| column.error())
        })
    });
    let input = format!("draft-name-{}", status.0);
    let error_id = format!("{input}-error");
    let described = error_id.clone();
    view! {
        <div class="field">
            <label class="label" for=input.clone()>{move || bt().column_name}</label>
            <input class="input" id=input autocomplete="off"
                aria-invalid=move || error.get().is_some().to_string()
                aria-describedby=move || error.get().map(|_| described.clone())
                readonly=columns_sending
                prop:value=value
                on:input=move |ev| {
                    store.send(Msg::BoardColumnNamed(status.clone(), event_target_value(&ev)));
                }/>
            {move || error.get().map(|error| view! {
                <p class="err" id=error_id.clone()>
                    <i class="dot sm signal"></i>
                    {match error {
                        ColumnNameError::Missing => bt().name_missing,
                        ColumnNameError::TooLong => bt().name_too_long,
                    }}
                </p>
            })}
        </div>
    }
}

/// The limit of a column, as typed, with what is wrong under it (E5-2).
#[component]
fn DraftLimitField(at: usize, status: StatusId) -> impl IntoView {
    let store = store();
    let column = move |of: fn(&DraftColumn) -> String| {
        store.project(|page| {
            page.board()
                .arranging()
                .and_then(|draft| draft.columns().get(at))
                .map(of)
                .unwrap_or_default()
        })
    };
    let value = move || column(|column| column.limit().to_owned());
    // Every box has this field: it says which column is its own.
    let label = move || {
        let of = column(DraftColumn::label);
        format!("{}: {of}", bt().column_limit)
    };
    let error = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .arranging()
                .and_then(|draft| draft.columns().get(at))
                .is_some_and(DraftColumn::has_limit_error)
        })
    });
    let input = format!("draft-limit-{}", status.0);
    let error_id = format!("{input}-error");
    let described = error_id.clone();
    view! {
        <div class="field draft-limit">
            <label class="label" for=input.clone()>{move || bt().column_limit}</label>
            <input class="input" id=input autocomplete="off" inputmode="numeric"
                aria-label=label
                aria-invalid=move || error.get().to_string()
                aria-describedby=move || error.get().then(|| described.clone())
                readonly=columns_sending
                prop:value=value
                on:input=move |ev| {
                    store.send(Msg::BoardColumnLimitTyped(status.clone(), event_target_value(&ev)));
                }/>
            {move || error.get().then(|| view! {
                <p class="err" id=error_id.clone()>
                    <i class="dot sm signal"></i>{move || bt().column_limit_invalid}
                </p>
            })}
        </div>
    }
}

pub(super) fn type_name(issue_type: IssueType) -> &'static str {
    let names = bt().issue_types;
    match issue_type {
        IssueType::Epic => names[0],
        IssueType::Story => names[1],
        IssueType::Task => names[2],
        IssueType::Bug => names[3],
        IssueType::Subtask => names[4],
    }
}

pub(super) fn type_class(issue_type: IssueType) -> &'static str {
    match issue_type {
        IssueType::Epic => "itype epic",
        IssueType::Story => "itype story",
        IssueType::Task => "itype task",
        IssueType::Bug => "itype bug",
        IssueType::Subtask => "itype subtask",
    }
}

/// What a card says of an issue.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Card {
    issue: BoardIssue,
    /// The key of its parent.
    parent: Option<String>,
    /// The name of its sprint, if it is in one (E6-2, D55).
    sprint: Option<String>,
    /// The keys of the issues it waits for (E4-9, D78).
    waits_for: Vec<String>,
    /// Its status, in a column of several (E5-5, D98).
    status: Option<String>,
}

/// A card of the board: the key, the type and the title of an issue
/// (D44). A click opens its panel (E4-2); whoever may write drags it to
/// another place or column (E5-4, D54): a mouse or a pen once it moves a
/// few pixels, a finger once it holds it for [`HOLD`]. Whoever only reads
/// gets no handler to drag it.
#[component]
fn IssueCard(card: Card, column: StatusId, writes: bool, cards: CardDragging) -> impl IntoView {
    let store = store();
    let Card {
        issue,
        parent,
        sprint,
        waits_for,
        status,
    } = card;
    let id = issue.id.clone();
    let label = {
        let title = format!("{} · {}", issue.key, issue.title);
        let status = status.clone();
        move || match &status {
            Some(status) => format!("{title} · {}", around(bt().card_status, status)),
            None => title.clone(),
        }
    };
    let issue_type = issue.issue_type;
    let content = view! {
        <div class="card-top">
            <span class="key">{issue.key.clone()}</span>
            <span class=type_class(issue_type)>{move || type_name(issue_type)}</span>
        </div>
        <p class="card-title">{issue.title.clone()}</p>
        {status.map(|status| view! {
            <p class="card-status">{move || around(bt().card_status, &status)}</p>
        })}
        {parent.map(|parent| {
            let words = move || if issue_type == IssueType::Subtask { bt().parent_of } else { bt().in_epic };
            view! { <p class="card-parent">{move || around(words(), &parent)}</p> }
        })}
        {sprint.map(|sprint| view! { <p class="card-sprint">{sprint}</p> })}
        {(!waits_for.is_empty()).then(|| {
            let keys = waits_for.join(", ");
            view! { <p class="card-blocked">{move || around(bt().waits_for, &keys)}</p> }
        })}
    };
    let opened = id.clone();
    let typed = id.clone();
    let open_on_key = move |ev: ev::KeyboardEvent| {
        if ev.key() == "Enter" || ev.key() == " " {
            ev.prevent_default();
            store.send(Msg::IssueOpened(typed.clone()));
        }
    };
    if !writes {
        return view! {
            <article class="card" role="button" tabindex="0" aria-label=label data-issue=id.0.clone()
                on:click=move |_| store.send(Msg::IssueOpened(opened.clone()))
                on:keydown=open_on_key>
                {content}
            </article>
        }
        .into_any();
    }
    // A card that leaves the board while it is pressed or dragged (its
    // issues read again, the page left) puts the drag away.
    {
        let id = id.clone();
        on_cleanup(move || {
            if cards.holds(&id) {
                cards.end(false);
            }
        });
    }
    let draggable = Memo::new(move |_| store.project(|page| page.can_drag_cards()));
    let lifted = {
        let id = id.clone();
        move || {
            cards
                .drag
                .with(|drag| drag.as_ref().is_some_and(|drag| drag.issue == id))
        }
    };
    // The gap above this card, where the dragged one would land.
    let gap_above = {
        let id = id.clone();
        move || {
            cards.drag.with(|drag| {
                drag.as_ref().is_some_and(|drag| {
                    drag.issue != id
                        && drag.target.as_ref().is_some_and(|target| {
                            target.status == column && target.below.as_ref() == Some(&id)
                        })
                })
            })
        }
    };
    // Dropped, with its move on its way.
    let waiting = {
        let id = id.clone();
        Memo::new(move |_| store.project(|page| page.board().moving_card() == Some(&id)))
    };
    let pressed = id.clone();
    view! {
        <article class="card" role="button" tabindex="0" aria-label=label data-issue=id.0.clone()
            aria-roledescription=move || bt().card_role
            aria-describedby="card-help"
            aria-busy=move || waiting.get().to_string()
            class:draggable=move || draggable.get()
            class:lifted=lifted
            class:gap-above=gap_above
            class:waiting=move || waiting.get()
            on:click=move |_| {
                if cards.swallow_click.get_value() {
                    cards.swallow_click.set_value(false);
                    return;
                }
                store.send(Msg::IssueOpened(opened.clone()));
            }
            on:keydown=open_on_key
            on:pointerdown=move |ev: ev::PointerEvent| cards.pressed(&ev, pressed.clone())
            on:pointermove=move |ev: ev::PointerEvent| cards.moved(&ev)
            on:pointerup=move |ev: ev::PointerEvent| cards.released(&ev)
            on:pointercancel=move |_| cards.end(false)
            on:lostpointercapture=move |_| cards.end(false)
            // A finger that lifted a card drags it; the board stays put.
            on:touchmove=move |ev| {
                if cards.drag.with_untracked(Option::is_some) {
                    ev.prevent_default();
                }
            }
            // Holding a finger on a card opens no menu of the browser.
            on:contextmenu=move |ev| {
                if cards.is_busy() {
                    ev.prevent_default();
                }
            }>
            {content}
        </article>
    }
    .into_any()
}

fn title_error_text(error: IssueTitleError) -> &'static str {
    match error {
        IssueTitleError::Missing => bt().title_missing,
        IssueTitleError::TooLong => bt().title_too_long,
    }
}

fn parent_error_text(error: ParentError) -> &'static str {
    match error {
        ParentError::Missing => bt().parent_missing,
        ParentError::NoLongerFits => bt().parent_no_longer_fits,
    }
}

/// The modal that creates an issue (E4-1, D44).
#[component]
fn NewIssueDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let form = move |read: fn(&ceiba_ui::screens::board::NewIssueForm) -> String| {
        store
            .project(|page| page.board().creating().map(read))
            .unwrap_or_default()
    };
    let issue_type = move || {
        store
            .project(|page| page.board().creating().map(|form| form.issue_type()))
            .unwrap_or(IssueType::Task)
    };
    let sending = move || {
        store
            .project(|page| page.board().creating().map(|form| form.is_sending()))
            .unwrap_or(false)
    };
    let title_error =
        move || store.project(|page| page.board().creating().and_then(|form| form.title_error()));
    let parent_error =
        move || store.project(|page| page.board().creating().and_then(|form| form.parent_error()));
    let notice =
        move || store.project(|page| page.board().creating().and_then(|form| form.notice()));
    let chosen_parent = move || {
        store
            .project(|page| {
                page.board()
                    .creating()
                    .and_then(|form| form.parent().cloned())
            })
            .map(|parent| parent.0)
            .unwrap_or_default()
    };
    let options = move || {
        store.project(|page| {
            let board = page.board();
            let issue_type = board
                .creating()
                .map_or(IssueType::Task, |form| form.issue_type());
            board
                .parent_options(issue_type)
                .into_iter()
                .map(|issue| {
                    (
                        issue.id.0.clone(),
                        format!("{} · {}", issue.key, issue.title),
                    )
                })
                .collect::<Vec<_>>()
        })
    };
    view! {
        <Modal title_id="issue-title" help_id="issue-help">
            <form class="create" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::NewIssueSubmitted);
            }>
                <div class="dlg-head">
                    <div>
                        <h2 id="issue-title">{move || bt().new_issue}</h2>
                        <p id="issue-help">{move || bt().new_issue_help}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <fieldset class="field">
                        <legend class="label">{move || bt().issue_type}</legend>
                        <div class="seg types" role="radiogroup">
                            {IssueType::ALL.into_iter().map(|option| view! {
                                <label>
                                    <input type="radio" name="issue-type"
                                        checked=move || issue_type() == option
                                        disabled=sending
                                        on:change=move |_| store.send(Msg::NewIssueTypeChosen(option))/>
                                    {move || type_name(option)}
                                </label>
                            }).collect_view()}
                        </div>
                    </fieldset>
                    <div class="field">
                        <label class="label" for="issue-title-input">{move || bt().title}</label>
                        <input id="issue-title-input" class="input" maxlength="255" autocomplete="off" autofocus
                            aria-invalid=move || title_error().is_some().to_string()
                            aria-describedby="issue-title-msg"
                            readonly=sending
                            prop:value=move || form(|form| form.title().to_owned())
                            on:input=move |ev| store.send(Msg::NewIssueTitleTyped(event_target_value(&ev)))/>
                        <div id="issue-title-msg">
                            {move || title_error().map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{title_error_text(error)}</p>
                            })}
                        </div>
                    </div>
                    <div class="field">
                        <label class="label" for="issue-description">{move || bt().description}</label>
                        <textarea id="issue-description" class="input area" rows="4"
                            readonly=sending
                            prop:value=move || form(|form| form.description().to_owned())
                            on:input=move |ev| store.send(Msg::NewIssueDescriptionTyped(event_target_value(&ev)))></textarea>
                    </div>
                    {move || (issue_type() != IssueType::Epic).then(|| view! {
                        <div class="field">
                            <label class="label" for="issue-parent">{move || bt().parent}</label>
                            <select id="issue-parent" class="input"
                                aria-invalid=move || parent_error().is_some().to_string()
                                aria-describedby="issue-parent-msg"
                                disabled=sending
                                prop:value=chosen_parent
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    let parent = (!value.is_empty()).then_some(IssueId(value));
                                    store.send(Msg::NewIssueParentChosen(parent));
                                }>
                                <option value="">{move || if issue_type() == IssueType::Subtask { bt().choose_parent } else { bt().no_epic }}</option>
                                {move || options().into_iter().map(|(id, label)| view! {
                                    <option value=id.clone() selected=move || chosen_parent() == id>{label}</option>
                                }).collect_view()}
                            </select>
                            <div id="issue-parent-msg">
                                {move || parent_error().map(|error| view! {
                                    <p class="err"><i class="dot sm signal"></i>{parent_error_text(error)}</p>
                                })}
                            </div>
                        </div>
                    })}
                    {move || notice().map(|notice| match notice {
                        IssueFormNotice::ChangedMeanwhile => view! {
                            <NoticeBox notice=move || bt().form_changed_meanwhile dot="dot signal"/>
                        }.into_any(),
                        IssueFormNotice::Preparing => view! {
                            <NoticeBox notice=move || bt().form_preparing dot="dot ro"/>
                        }.into_any(),
                        IssueFormNotice::Unreachable => view! {
                            <NoticeBox notice=move || t().unexpected dot="dot signal"/>
                        }.into_any(),
                        IssueFormNotice::Failed(failure) => view! {
                            <FailureNotice failure=failure/>
                        }.into_any(),
                    })}
                </div>
                <div class="dlg-foot">
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::NewIssueCancelled)>{move || t().cancel}</button>
                    <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                        {move || if sending() {
                            view! { <Spinner/> {bt().creating} }.into_any()
                        } else {
                            view! { <PlusIcon/> {bt().create} }.into_any()
                        }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

/// The text of the error of an edited issue (E4-2).
pub(super) fn edit_error_text(error: IssueEditError) -> &'static str {
    match error {
        IssueEditError::TitleMissing => bt().title_missing,
        IssueEditError::TitleTooLong => bt().title_too_long,
        IssueEditError::ParentMissing => bt().parent_missing,
        IssueEditError::ParentNoLongerFits => bt().parent_no_longer_fits,
        IssueEditError::AssigneeNotAllowed => bt().assignee_not_allowed,
        IssueEditError::EpicWithPoints => bt().epic_with_points,
        IssueEditError::PointsInvalid => bt().points_invalid,
        IssueEditError::LabelEmpty => bt().label_empty,
        IssueEditError::LabelTooLong => bt().label_too_long,
        IssueEditError::TooManyLabels => bt().too_many_labels,
        IssueEditError::LabelRepeated => bt().label_repeated,
        IssueEditError::LabelInvalidCharacter => bt().label_invalid_character,
        IssueEditError::StartAfterDue => bt().start_after_due,
        IssueEditError::InvalidDate => bt().invalid_date,
        IssueEditError::SprintUnavailable => bt().sprint_unavailable,
        IssueEditError::SprintNotAllowed => bt().sprint_not_allowed,
        IssueEditError::VersionUnavailable => bt().version_unavailable,
        IssueEditError::VersionNotAllowed => bt().version_not_allowed,
        IssueEditError::BlockerGone => bt().blocker_gone,
        IssueEditError::BlockedInCircle => bt().blocked_in_circle,
        IssueEditError::TooManyBlockers => bt().too_many_blockers,
    }
}

/// The name of a priority as the interface writes it (E4-2).
pub(super) fn priority_text(priority: Priority) -> &'static str {
    let index = Priority::ALL
        .iter()
        .position(|candidate| *candidate == priority)
        .unwrap_or(0);
    bt().priorities[index]
}

/// An issue named from the panel of another (E4-9, D78).
#[derive(Debug, Clone, PartialEq, Eq)]
struct LinkedIssue {
    id: IssueId,
    key: String,
    title: String,
    done: bool,
}

impl LinkedIssue {
    fn of(issue: &BoardIssue, done: bool) -> Self {
        Self {
            id: issue.id.clone(),
            key: issue.key.clone(),
            title: issue.title.clone(),
            done,
        }
    }
}

/// Issues that open in the panel, in place of the one it shows.
#[component]
fn IssueLinks(issues: Vec<LinkedIssue>) -> impl IntoView {
    let store = store();
    view! {
        <ul class="issue-links">
            {issues.into_iter().map(|issue| {
                let (id, done) = (issue.id, issue.done);
                view! {
                    <li>
                        <button type="button" class="issue-link"
                            on:click=move |_| store.send(Msg::IssueOpened(id.clone()))>
                            <span class="key">{issue.key}</span>
                            <span>{issue.title}</span>
                        </button>
                        {done.then(|| view! { <span class="issue-link-done">{move || bt().blocker_done}</span> })}
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

/// The panel of an issue (E4-2): the issue as it is, or its edit form.
#[component]
pub(super) fn IssuePanelDialog() -> impl IntoView {
    use ceiba_ui::gateway::AccountId;
    let store = store();
    let t = move || store.texts();
    let language = move || store.with(|app| app.language());
    let issue = Memo::new(move |_| {
        store.project(|page| {
            let board = page.board();
            let panel = board.panel()?;
            board.issue(panel.issue()).cloned()
        })
    });
    let issue = move || issue.get();
    let form = Memo::new(move |_| {
        store.project(|page| page.board().panel().and_then(|panel| panel.form().cloned()))
    });
    let form = move || form.get();
    let sending = move || form().is_some_and(|form| form.is_sending());
    let error = move || form().and_then(|form| form.error());
    let notice = move || form().and_then(|form| form.notice());
    let writable = Memo::new(move |_| store.project(|page| page.writes()));
    let writable = move || writable.get();
    let members = Memo::new(move |_| {
        store.project(|page| match page.members() {
            Loadable::Loaded(members) => members.clone(),
            _ => Vec::new(),
        })
    });
    let members = move || members.get();
    let moving = Memo::new(move |_| {
        store.project(|page| page.board().panel().is_some_and(|panel| panel.is_moving()))
    });
    let moving = move || moving.get();
    // Any move of the project on its way, also a card dropped on the board
    // or one sent from a panel closed: one at a time (D54).
    let other_move = Memo::new(move |_| store.project(|page| page.board().is_moving_an_issue()));
    let other_move = move || other_move.get();
    let move_notice = Memo::new(move |_| {
        store.project(|page| page.board().panel().and_then(|panel| panel.move_notice()))
    });
    let move_notice = move || move_notice.get();
    // «Subir» and «Bajar» (E5-4, D54): disabled with `aria-disabled`, so
    // the button keeps the focus while its move is on its way.
    let can_move_up = Memo::new(move |_| store.project(|page| page.can_move_up()));
    let can_move_up = move || can_move_up.get();
    let can_move_down = Memo::new(move |_| store.project(|page| page.can_move_down()));
    let can_move_down = move || can_move_down.get();
    let orders_in_column = Memo::new(move |_| store.project(|page| page.panel_orders_in_column()));
    let orders_in_column = move || orders_in_column.get();
    // Deleting the issue (E4-8).
    let confirming = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .panel()
                .is_some_and(|panel| panel.is_confirming_delete())
        })
    });
    let confirming = move || confirming.get();
    let deleting = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .panel()
                .is_some_and(|panel| panel.is_deleting())
        })
    });
    let deleting = move || deleting.get();
    let delete_notice = Memo::new(move |_| {
        store.project(|page| page.board().panel().and_then(|panel| panel.delete_notice()))
    });
    let delete_notice = move || delete_notice.get();
    // The comments of the issue in the panel (E4-4, D49).
    // Memos, so that what reads them is drawn again only when they change:
    // typing in the box must not rebuild the list, nor the box itself.
    let comments = Memo::new(move |_| {
        store
            .project(|page| page.board().panel().map(|panel| panel.comments().clone()))
            .unwrap_or(Loadable::Loading)
    });
    let comments = move || comments.get();
    let issue_key = Signal::derive(move || issue().map(|issue| issue.key).unwrap_or_default());
    let watchers = Memo::new(move |_| {
        store
            .project(|page| page.board().panel().map(|panel| panel.watchers().clone()))
            .unwrap_or(Loadable::Loading)
    });
    let watchers = move || watchers.get();
    let watching = Memo::new(move |_| {
        let account = store.with(|app| app.session().map(|session| session.account_id.clone()));
        store.project(|page| {
            account.as_ref().is_some_and(|account| {
                page.board()
                    .panel()
                    .is_some_and(|panel| panel.is_watching(account))
            })
        })
    });
    let watching = move || watching.get();
    let knows_watchers = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .panel()
                .is_some_and(|panel| panel.knows_watchers())
        })
    });
    let knows_watchers = move || knows_watchers.get();
    let watch_saving = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .panel()
                .is_some_and(|panel| panel.is_saving_watch())
        })
    });
    let watch_saving = move || watch_saving.get();
    let watch_notice = Memo::new(move |_| {
        store.project(|page| page.board().panel().and_then(|panel| panel.watch_notice()))
    });
    let watch_notice = move || watch_notice.get();
    let panel_tab =
        Memo::new(move |_| store.project(|page| page.board().panel().map(|panel| panel.tab())));
    let panel_tab = move || panel_tab.get();
    let history = Memo::new(move |_| {
        store
            .project(|page| page.board().panel().map(|panel| panel.history().clone()))
            .unwrap_or(Loadable::Loading)
    });
    let history = move || history.get();
    // The next page of the history (D50): whether one follows, whether it
    // is on its way, and whether the last one failed.
    let history_more = Memo::new(move |_| {
        store.project(|page| {
            page.board().panel().map_or((false, false, false), |panel| {
                (
                    panel.has_more_history(),
                    panel.is_loading_more_history(),
                    panel.more_history_failed(),
                )
            })
        })
    });
    let history_more = move || history_more.get();
    let comment_draft = Memo::new(move |_| {
        store
            .project(|page| {
                page.board()
                    .panel()
                    .map(|panel| panel.comment_draft().to_owned())
            })
            .unwrap_or_default()
    });
    let comment_draft = move || comment_draft.get();
    let sending_comment = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .panel()
                .is_some_and(|panel| panel.is_sending_comment())
        })
    });
    let sending_comment = move || sending_comment.get();
    let comment_error = Memo::new(move |_| {
        store.project(|page| page.board().panel().and_then(|panel| panel.comment_error()))
    });
    let comment_error = move || comment_error.get();
    let comment_notice = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .panel()
                .and_then(|panel| panel.comment_notice())
        })
    });
    let comment_notice = move || comment_notice.get();
    // The statuses it may move to (E4-3): every column but the ones being
    // removed, by identifier and name.
    let status_options = move || -> Vec<(String, String)> {
        store.project(|page| {
            page.board()
                .status_options()
                .into_iter()
                .map(|column| (column.id.0.clone(), column.name.clone()))
                .collect::<Vec<_>>()
        })
    };
    // The status stored, set again on the selector whenever a move ends: the
    // browser already shows the status chosen, and after a refusal the
    // issue did not change, so reading only the issue would leave the
    // refused status on screen (E4-3).
    let status_id = move || {
        let _ = (moving(), move_notice());
        issue().map(|issue| issue.status.0).unwrap_or_default()
    };
    let status_name = move || {
        let issue = issue()?;
        store.project(|page| {
            page.board()
                .status(&issue.status)
                .map(|status| status.name.clone())
        })
    };
    let parent_key = move || {
        let issue = issue()?;
        store.project(|page| page.board().parent_key(&issue).map(str::to_owned))
    };
    // Where the issue is planned (E6-2, D55): its sprint, its parent's for a
    // subtask, or the backlog. An epic is in none.
    let sprint_name = move || {
        let issue = issue()?;
        if issue.issue_type == IssueType::Epic {
            return None;
        }
        store.project(|page| match page.board().sprint_of(&issue) {
            _ if !page.shows_sprints() => None,
            Some(sprint) => sprint_text(page.sprint_label(sprint), bt()),
            None => Some(bt().backlog.to_owned()),
        })
    };
    // The sprints an issue may go to (E6-2, D55), and the one it has even if
    // it was closed, so the selector keeps showing it.
    let sprint_options = move || {
        let kept = issue().and_then(|issue| issue.sprint);
        store.project(|page| {
            let mut options: Vec<(String, String)> = page
                .sprint_options()
                .into_iter()
                .map(|sprint| (sprint.id.clone(), sprint.name.clone()))
                .collect();
            if let Some(kept) = kept
                && !options.iter().any(|(id, _)| *id == kept)
            {
                let name =
                    sprint_text(page.sprint_label(&kept), bt()).unwrap_or_else(|| "…".to_owned());
                options.push((kept, name));
            }
            options
        })
    };
    // The version it goes in (E7-1, D84), its parent's for a subtask.
    let version_name = move || {
        let issue = issue()?;
        store.project(|page| {
            let id = page.board().version_of(&issue)?;
            Some(version_text(page, id))
        })
    };
    // The versions it may go to, and the one it has: its name may not be
    // read yet, but the selector never loses it.
    let version_options = move || {
        let Some(issue) = issue() else {
            return Vec::new();
        };
        store.project(|page| {
            let mut options: Vec<(String, String)> = page
                .version_options(&issue)
                .into_iter()
                .map(|version| (version.id.clone(), version.name.clone()))
                .collect();
            if let Some(kept) = &issue.version
                && !options.iter().any(|(id, _)| id == kept)
            {
                options.push((kept.clone(), version_text(page, kept)));
            }
            options
        })
    };
    let chosen_version = move || {
        store.project(|page| {
            let form = page.board().panel()?.form()?;
            form.version().map(str::to_owned)
        })
    };
    // What must be done before the issue and what waits for it (E4-9, D78):
    // each with its key and title, and whether it is done.
    let blockers = Memo::new(move |_| {
        store.project(|page| {
            let board = page.board();
            let shown = board.panel().and_then(|panel| board.issue(panel.issue()));
            let ids = shown.map_or(&[][..], |issue| &issue.blocked_by[..]);
            ids.iter()
                .filter_map(|id| board.issue(id))
                .map(|issue| LinkedIssue::of(issue, board.is_done(issue)))
                .collect::<Vec<_>>()
        })
    });
    let blockers = move || blockers.get();
    let blocks = Memo::new(move |_| {
        store.project(|page| {
            let board = page.board();
            let shown = board.panel().and_then(|panel| board.issue(panel.issue()));
            shown.map_or_else(Vec::new, |issue| {
                let blocks = board.blocks(issue).into_iter();
                blocks.map(|issue| LinkedIssue::of(issue, false)).collect()
            })
        })
    });
    let blocks = move || blocks.get();
    // In the edit form: the chosen ones still listed, and the ones to add.
    let chosen_blockers = Memo::new(move |_| {
        store.project(|page| {
            let board = page.board();
            let form = board.panel().and_then(|panel| panel.form());
            let ids = form.map_or(&[][..], IssueEditForm::blocked_by);
            ids.iter()
                .filter_map(|id| board.issue(id))
                .map(|issue| LinkedIssue::of(issue, board.is_done(issue)))
                .collect::<Vec<_>>()
        })
    });
    let blocker_options = Memo::new(move |_| {
        store.project(|page| {
            let board = page.board();
            let Some(panel) = board.panel() else {
                return Vec::new();
            };
            let chosen = panel.form().map_or(&[][..], IssueEditForm::blocked_by);
            board
                .blocker_options(panel.issue(), chosen)
                .into_iter()
                .map(|issue| LinkedIssue::of(issue, false))
                .collect::<Vec<_>>()
        })
    });
    let name_of =
        move |account: &AccountId| account_name(&members(), account, bt().unknown_account);
    let issue_label = move |id: &str| {
        store.project(|page| {
            page.board()
                .issues()
                .iter()
                .find(|issue| issue.id.0 == id)
                .map(|issue| format!("{} · {}", issue.key, issue.title))
        })
    };
    // A sprint of the list by its name (E6-2, D55).
    let sprint_label =
        move |id: &str| store.project(|page| sprint_text(page.sprint_label(id), bt()));
    let version_label = move |id: &str| {
        store.project(|page| page.versions().find(id).map(|version| version.name.clone()))
    };
    let history_line = move |entry: &IssueHistoryEntry| {
        history_sentence(
            entry,
            bt(),
            &name_of,
            &issue_label,
            &sprint_label,
            &version_label,
        )
    };
    let assignees = move || {
        // Untouched, the issue keeps who it has, who may have left (E4-2).
        let current = issue().and_then(|issue| issue.assignee);
        assignee_options(members(), current.as_ref(), bt().unknown_account)
    };
    let parent_options = move || -> Vec<(String, String)> {
        let Some(issue_type) = issue().map(|issue| issue.issue_type) else {
            return Vec::new();
        };
        // The parent it has stays offered even if it is now in a closed
        // sprint (D58), so saving never drops it unasked.
        let current = issue().and_then(|issue| issue.parent);
        store.project(|page| {
            page.board()
                .parent_options_keeping(issue_type, current.as_ref())
                .into_iter()
                .map(|parent| {
                    (
                        parent.id.0.clone(),
                        format!("{} · {}", parent.key, parent.title),
                    )
                })
                .collect::<Vec<_>>()
        })
    };
    let field_error = move |field: EditField| error().filter(|error| error.field() == field);
    // Read once and untracked, when the panel opens: the type of an issue
    // does not change.
    let is_epic = untrack(issue).is_some_and(|issue| issue.issue_type == IssueType::Epic);
    let subtask = untrack(issue).is_some_and(|issue| issue.issue_type == IssueType::Subtask);
    // Only a story, a task or a bug has a sprint of its own (E6-2, D55).
    // None in a continuous board, where it keeps the one it has (E5-3).
    let takes_sprint =
        untrack(|| issue().is_some_and(|issue| store.project(|page| page.offers_sprint(&issue))));
    view! {
        <Modal title_id="issue-panel-title" help_id="issue-panel-help"
            class="issue-panel" close=Msg::IssuePanelClosed>
            <div class="dlg-head">
                <div>
                    <h2 id="issue-panel-title">
                        {move || issue().map(|issue| format!("{} · {}", issue.key, type_name(issue.issue_type))).unwrap_or_default()}
                    </h2>
                    <p id="issue-panel-help">
                        {move || issue().map(|issue| issue.title).unwrap_or_default()}
                    </p>
                </div>
                <CloseButton close=Msg::IssuePanelClosed/>
            </div>
            <div class="dlg-body">
                {move || if writable() && form().is_none() {
                    // Saved on choosing, without «Editar» (E4-3, D47).
                    view! {
                        <div class="field">
                            <label class="label" for="issue-status">{move || bt().status}</label>
                            <select id="issue-status" class="input" disabled=move || other_move() || confirming() || deleting()
                                aria-busy=move || moving().to_string()
                                prop:value=status_id
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    store.send(Msg::IssueStatusChosen(StatusId(value)));
                                }>
                                {move || status_options().into_iter().map(|(id, name)| view! {
                                    <option value=id>{name}</option>
                                }).collect_view()}
                            </select>
                            // One place up or down in its column, for the
                            // keyboard and screen readers (E5-4, D54); not
                            // in the backlog view, whose rows have their
                            // own (E6-4, D57).
                            <div class="panel-order" role="group" aria-label=move || bt().order_label
                                hidden=move || !orders_in_column()>
                                <button class="btn second small" type="button" id="issue-move-up"
                                    aria-label=move || bt().move_up_label
                                    aria-disabled=move || (!can_move_up()).to_string()
                                    on:click=move |_| store.send(Msg::MoveUpPressed)>
                                    {menu_icon("M3 10l5-5 5 5")}{move || bt().move_up}
                                </button>
                                <button class="btn second small" type="button" id="issue-move-down"
                                    aria-label=move || bt().move_down_label
                                    aria-disabled=move || (!can_move_down()).to_string()
                                    on:click=move |_| store.send(Msg::MoveDownPressed)>
                                    {menu_icon("M3 6l5 5 5-5")}{move || bt().move_down}
                                </button>
                            </div>
                            {move || moving().then(|| view! {
                                <p class="help"><Spinner/> {move || bt().moving}</p>
                            })}
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <p class="panel-status">
                            {move || status_name().unwrap_or_default()}
                        </p>
                    }.into_any()
                }}
                {move || delete_notice().map(|notice| match notice {
                    IssueDeleteNotice::HasChildren => view! {
                        <NoticeBox notice=move || bt().delete_has_children dot="dot signal"/>
                    }.into_any(),
                    IssueDeleteNotice::Unreachable => view! {
                        <NoticeBox notice=move || bt().delete_unreachable dot="dot signal"/>
                    }.into_any(),
                    IssueDeleteNotice::Failed(failure) => view! {
                        <FailureNotice failure=failure/>
                    }.into_any(),
                })}
                {move || confirming().then(|| view! {
                    <DeleteConfirmation/>
                })}
                {move || move_notice().map(|notice| match notice {
                    IssueMoveNotice::ChangedMeanwhile => view! {
                        <NoticeBox notice=move || bt().move_changed_meanwhile dot="dot signal"/>
                    }.into_any(),
                    IssueMoveNotice::StatusGone => view! {
                        <NoticeBox notice=move || bt().move_status_gone dot="dot signal"/>
                    }.into_any(),
                    IssueMoveNotice::Unreachable => view! {
                        <NoticeBox notice=move || bt().move_unreachable dot="dot signal"/>
                    }.into_any(),
                    IssueMoveNotice::RankExhausted => view! {
                        <NoticeBox notice=move || bt().move_rank_exhausted dot="dot signal"/>
                    }.into_any(),
                    IssueMoveNotice::Failed(failure) => view! {
                        <FailureNotice failure=failure/>
                    }.into_any(),
                })}
                {move || issue().map(|issue| view! {
                    <div class="facts">
                        {issue.description.map(|description| view! {
                            <div><span class="label">{move || bt().description}</span><p>{description}</p></div>
                        })}
                        <div>
                            <span class="label">{move || bt().assignee}</span>
                            <span>{move || issue.assignee.as_ref().map(name_of).unwrap_or_else(|| bt().unassigned.to_owned())}</span>
                        </div>
                        <div>
                            <span class="label">{move || bt().priority}</span>
                            <span>{move || issue.priority.map(priority_text).unwrap_or(bt().no_priority)}</span>
                        </div>
                        <div>
                            <span class="label">{move || bt().points}</span>
                            <span>{move || issue.points.map(|points| points.to_string()).unwrap_or_default()}</span>
                        </div>
                        {move || parent_key().map(|key| view! {
                            <div><span class="label">{move || bt().epic}</span><span>{key}</span></div>
                        })}
                        {move || sprint_name().map(|name| view! {
                            <div><span class="label">{move || bt().sprint}</span><span>{name}</span></div>
                        })}
                        {move || version_name().map(|name| view! {
                            <div><span class="label">{move || bt().version}</span><span>{name}</span></div>
                        })}
                        {move || {
                            let waits_for = blockers();
                            (!waits_for.is_empty()).then(|| view! {
                                <div><span class="label">{move || bt().blocked_by}</span><IssueLinks issues=waits_for/></div>
                            })
                        }}
                        {move || {
                            let blocks = blocks();
                            (!blocks.is_empty()).then(|| view! {
                                <div><span class="label">{move || bt().blocks}</span><IssueLinks issues=blocks/></div>
                            })
                        }}
                        {(!issue.labels.is_empty()).then(|| view! {
                            <div><span class="label">{move || bt().labels}</span><span>{issue.labels.join(", ")}</span></div>
                        })}
                        {move || issue.start_date.clone().map(|date| view! {
                            <div><span class="label">{move || bt().start_date}</span><span>{date}</span></div>
                        })}
                        {move || issue.due_date.clone().map(|date| view! {
                            <div><span class="label">{move || bt().due_date}</span><span>{date}</span></div>
                        })}
                    </div>
                }.into_any())}
                {move || form().is_none().then(|| view! {
                    <section class="issue-watchers" aria-label=move || bt().watchers_label>
                        // The count only from a loaded list: never «0» while it is
                        // unknown (D50).
                        {move || match watchers() {
                            Loadable::Loaded(watchers) => Some(view! {
                                <div class="watcher-count">
                                    <strong>{watchers.len()}</strong>
                                    <span> {move || bt().watching_count}</span>
                                </div>
                            }),
                            _ => None,
                        }}
                        {move || match watchers() {
                            Loadable::Loading => view! {
                                <p class="help">{move || bt().watchers_loading}</p>
                            }.into_any(),
                            Loadable::Failed => view! {
                                <NoticeBox notice=move || bt().watchers_failed dot="dot signal"/>
                                <button class="btn second" type="button"
                                    on:click=move |_| store.send(Msg::RetryWatchersPressed)>
                                    {move || t().retry}
                                </button>
                            }.into_any(),
                            Loadable::Loaded(watchers) if !watchers.is_empty() => view! {
                                <p class="watcher-names">
                                    <span>{move || bt().watchers_label}</span>
                                    <span> {watchers.iter().map(|watcher| name_of(&watcher.account)).collect::<Vec<_>>().join(", ")}</span>
                                </p>
                            }.into_any(),
                            Loadable::Loaded(_) => ().into_any(),
                        }}
                        <button class="btn second" type="button"
                            aria-pressed=move || watching().to_string()
                            disabled=move || watch_saving() || !knows_watchers()
                            on:click=move |_| store.send(Msg::IssueWatchToggled)>
                            {move || if watch_saving() {
                                view! { <Spinner/> {move || bt().watch_saving} }.into_any()
                            } else if watching() {
                                view! { {move || bt().unwatch} }.into_any()
                            } else {
                                view! { {move || bt().watch} }.into_any()
                            }}
                        </button>
                        {move || watch_notice().map(|notice| match notice {
                            IssueWatchNotice::Unreachable => view! {
                                <NoticeBox notice=move || bt().watch_unreachable dot="dot signal"/>
                            }.into_any(),
                            IssueWatchNotice::Failed(failure) => view! {
                                <FailureNotice failure=failure/>
                            }.into_any(),
                            IssueWatchNotice::TooFast => view! {
                                <NoticeBox notice=move || bt().too_fast dot="dot signal"/>
                            }.into_any(),
                        })}
                    </section>
                    <Attachments/>
                    <SummarizeIssue key=issue_key/>
                    <IssueGitHubSection key=issue_key/>
                    <div class="issue-panel-tabs" role="tablist" aria-label=move || bt().issue_tabs_label>
                        <button class="btn second" role="tab" type="button" id="issue-comments-tab"
                            aria-selected=move || (panel_tab() == Some(IssuePanelTab::Comments)).to_string()
                            aria-controls="issue-comments-panel"
                            on:click=move |_| store.send(Msg::IssuePanelTabSelected(IssuePanelTab::Comments))>
                            {move || bt().comments}
                        </button>
                        <button class="btn second" role="tab" type="button" id="issue-history-tab"
                            aria-selected=move || (panel_tab() == Some(IssuePanelTab::History)).to_string()
                            aria-controls="issue-history-panel"
                            on:click=move |_| store.send(Msg::IssuePanelTabSelected(IssuePanelTab::History))>
                            {move || bt().history}
                        </button>
                    </div>
                })}
                {move || (form().is_none() && panel_tab() == Some(IssuePanelTab::Comments)).then(|| {
                    view! {
                        <section class="comments" id="issue-comments-panel" role="tabpanel"
                            aria-labelledby="issue-comments-tab">
                            // The list apart from the box: a list read again
                            // or the members arriving never rebuild the box.
                            {move || match comments() {
                                Loadable::Loading => view! {
                                    <p class="help">{move || bt().comments_loading}</p>
                                }.into_any(),
                                Loadable::Failed => view! {
                                    <NoticeBox notice=move || bt().comments_failed dot="dot signal"/>
                                    <button class="btn second" type="button"
                                        on:click=move |_| store.send(Msg::RetryCommentsPressed)>
                                        {move || bt().try_again}
                                    </button>
                                }.into_any(),
                                Loadable::Loaded(comments) if comments.is_empty() => view! {
                                    <p class="help">{move || bt().no_comments}</p>
                                }.into_any(),
                                Loadable::Loaded(comments) => view! {
                                    <ul class="comment-list">
                                        {comments.into_iter().map(|comment| view! {
                                            <li class="comment">
                                                <p class="comment-author">{name_of(&comment.author)}</p>
                                                <div class="comment-body"
                                                    inner_html=crate::markdown::to_html(&comment.body)></div>
                                            </li>
                                        }).collect_view()}
                                    </ul>
                                }.into_any(),
                            }}
                            {move || writable().then(|| view! {
                                <form class="comment-form" on:submit=move |ev: ev::SubmitEvent| {
                                    ev.prevent_default();
                                    store.send(Msg::IssueCommentSubmitted);
                                }>
                                    <label class="label" for="new-comment">{move || bt().comment_label}</label>
                                    <textarea id="new-comment" class="input area" rows="3"
                                        placeholder=move || bt().comment_placeholder
                                        aria-invalid=move || comment_error().is_some().to_string()
                                        prop:value=comment_draft
                                        on:input=move |ev| store.send(Msg::IssueCommentTyped(event_target_value(&ev)))></textarea>
                                    {move || comment_error().map(|error| view! {
                                        <p class="err"><i class="dot sm signal"></i>
                                            {match error {
                                                IssueCommentError::Empty => bt().comment_empty,
                                                IssueCommentError::TooLong => bt().comment_too_long,
                                            }}
                                        </p>
                                    })}
                                    {move || comment_notice().map(|notice| match notice {
                                        IssueCommentNotice::Unreachable => view! {
                                            <NoticeBox notice=move || bt().comment_unreachable dot="dot signal"/>
                                        }.into_any(),
                                        IssueCommentNotice::Failed(failure) => view! {
                                            <FailureNotice failure=failure/>
                                        }.into_any(),
                                        IssueCommentNotice::TooFast => view! {
                                            <NoticeBox notice=move || bt().too_fast dot="dot signal"/>
                                        }.into_any(),
                                    })}
                                    <button class="btn go" type="submit" disabled=sending_comment>
                                        {move || if sending_comment() {
                                            view! { <Spinner/> {move || bt().commenting} }.into_any()
                                        } else {
                                            {move || bt().comment}.into_any()
                                        }}
                                    </button>
                                </form>
                            })}
                        </section>
                    }
                })}
                {move || (form().is_none() && panel_tab() == Some(IssuePanelTab::History)).then(|| view! {
                    <section class="issue-history" id="issue-history-panel" role="tabpanel"
                        aria-labelledby="issue-history-tab">
                        {move || match history() {
                            Loadable::Loading => view! {
                                <p class="help">{move || bt().history_loading}</p>
                            }.into_any(),
                            Loadable::Failed => view! {
                                <NoticeBox notice=move || bt().history_failed dot="dot signal"/>
                                <button class="btn second" type="button"
                                    on:click=move |_| store.send(Msg::RetryIssueHistoryPressed)>
                                    {move || t().retry}
                                </button>
                            }.into_any(),
                            Loadable::Loaded(entries) if entries.is_empty() => view! {
                                <p class="help">{move || bt().no_history}</p>
                            }.into_any(),
                            Loadable::Loaded(entries) => view! {
                                <ol class="history-list">
                                    {entries.into_iter().map(|entry| {
                                        let line = history_line(&entry);
                                        let occurred_at = entry.occurred_at.clone();
                                        let datetime = entry.occurred_at;
                                        view! {
                                            <li>
                                                <span>{line}</span>
                                                <time datetime=datetime>
                                                    {move || time::local(&occurred_at, language(), true)}
                                                </time>
                                            </li>
                                        }
                                    }).collect_view()}
                                </ol>
                            }.into_any(),
                        }}
                        {move || {
                            let (more, loading, failed) = history_more();
                            (more || failed).then(|| view! {
                                {failed.then(|| view! {
                                    <NoticeBox notice=move || bt().history_failed dot="dot signal"/>
                                })}
                                <button class="btn second" type="button" disabled=loading
                                    on:click=move |_| store.send(Msg::LoadMoreHistoryPressed)>
                                    {move || if failed { t().retry } else { bt().history_more }}
                                </button>
                            })
                        }}
                    </section>
                })}
                {move || form().map(|form| {
                    let title = form.title().to_owned();
                    let description = form.description().to_owned();
                    let points = form.points().to_owned();
                    let labels = form.labels().to_owned();
                    let start_date = form.start_date().to_owned();
                    let due_date = form.due_date().to_owned();
                    let chosen_priority = form.priority();
                    let chosen_assignee = form.assignee().map(|account| account.0.clone());
                    let chosen_parent = form.parent().map(|parent| parent.0.clone());
                    let chosen_sprint = form.sprint().map(str::to_owned);
                    view! {
                    <form class="edit-issue" novalidate on:submit=move |ev: ev::SubmitEvent| {
                        ev.prevent_default();
                        store.send(Msg::IssueEditSubmitted);
                    }>
                        <div class="field">
                            <label class="label" for="edit-title">{move || bt().title}</label>
                            <input id="edit-title" class="input" maxlength="255" autofocus
                                readonly=sending
                                aria-invalid=move || field_error(EditField::Title).is_some().to_string()
                                prop:value=move || title.clone()
                                on:input=move |ev| store.send(Msg::IssueTitleTyped(event_target_value(&ev)))/>
                            {move || field_error(EditField::Title).map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                            })}
                        </div>
                        <div class="field">
                            <label class="label" for="edit-description">{move || bt().description}</label>
                            <textarea id="edit-description" class="input area" rows="4"
                                readonly=sending
                                prop:value=move || description.clone()
                                on:input=move |ev| store.send(Msg::IssueDescriptionTyped(event_target_value(&ev)))></textarea>
                        </div>
                        <div class="field">
                            <label class="label" for="edit-assignee">{move || bt().assignee}</label>
                            <select id="edit-assignee" class="input" disabled=sending
                                aria-invalid=move || field_error(EditField::Assignee).is_some().to_string()
                                prop:value=move || chosen_assignee.clone().unwrap_or_default()
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    let account = (!value.is_empty()).then_some(AccountId(value));
                                    store.send(Msg::IssueAssigneeChosen(account));
                                }>
                                <option value="">{move || bt().unassigned}</option>
                                {move || assignees().into_iter().map(|(id, name)| view! {
                                    <option value=id.clone()>{name}</option>
                                }).collect_view()}
                            </select>
                            {move || field_error(EditField::Assignee).map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                            })}
                        </div>
                        <div class="field">
                            <label class="label" for="edit-priority">{move || bt().priority}</label>
                            <select id="edit-priority" class="input" disabled=sending
                                prop:value=move || chosen_priority.map(Priority::as_str).unwrap_or_default().to_owned()
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    store.send(Msg::IssuePriorityChosen(Priority::parse(&value)));
                                }>
                                <option value="">{move || bt().no_priority}</option>
                                {Priority::ALL.into_iter().map(|priority| view! {
                                    <option value=priority.as_str()>{priority_text(priority)}</option>
                                }).collect_view()}
                            </select>
                        </div>
                        <div class="field">
                            <label class="label" for="edit-points">{move || bt().points}</label>
                            <input id="edit-points" class="input" type="number" min="0" autocomplete="off"
                                readonly=sending
                                aria-invalid=move || field_error(EditField::Points).is_some().to_string()
                                prop:value=move || points.clone()
                                on:input=move |ev| store.send(Msg::IssuePointsTyped(event_target_value(&ev)))/>
                            {move || field_error(EditField::Points).map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                            })}
                        </div>
                        {(!is_epic).then(|| view! {
                            <div class="field">
                                <label class="label" for="edit-parent">{move || bt().epic}</label>
                                <select id="edit-parent" class="input" disabled=sending
                                    aria-invalid=move || field_error(EditField::Parent).is_some().to_string()
                                    prop:value=move || chosen_parent.clone().unwrap_or_default()
                                    on:change=move |ev| {
                                        let value = event_target_value(&ev);
                                        let parent = (!value.is_empty()).then_some(IssueId(value));
                                        store.send(Msg::IssueParentChosen(parent));
                                    }>
                                    <option value="">{move || if subtask { bt().choose_parent } else { bt().no_epic }}</option>
                                    {move || parent_options().into_iter().map(|(id, label)| view! {
                                        <option value=id.clone()>{label}</option>
                                    }).collect_view()}
                                </select>
                                {move || field_error(EditField::Parent).map(|error| view! {
                                    <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                                })}
                            </div>
                        })}
                        {takes_sprint.then(|| view! {
                            <div class="field">
                                <label class="label" for="edit-sprint">{move || bt().sprint}</label>
                                <select id="edit-sprint" class="input" disabled=sending
                                    aria-invalid=move || field_error(EditField::Sprint).is_some().to_string()
                                    prop:value=move || chosen_sprint.clone().unwrap_or_default()
                                    on:change=move |ev| {
                                        let value = event_target_value(&ev);
                                        store.send(Msg::IssueSprintChosen((!value.is_empty()).then_some(value)));
                                    }>
                                    <option value="">{move || bt().backlog}</option>
                                    {move || sprint_options().into_iter().map(|(id, name)| view! {
                                        <option value=id>{name}</option>
                                    }).collect_view()}
                                </select>
                                {move || field_error(EditField::Sprint).map(|error| view! {
                                    <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                                })}
                            </div>
                        })}
                        {(!subtask).then(|| view! {
                            <div class="field">
                                <label class="label" for="edit-version">{move || bt().version}</label>
                                // Each option says whether it is the chosen one: the
                                // versions may arrive after the form opens.
                                <select id="edit-version" class="input" disabled=sending
                                    aria-invalid=move || field_error(EditField::Version).is_some().to_string()
                                    on:change=move |ev| {
                                        let value = event_target_value(&ev);
                                        store.send(Msg::IssueVersionChosen((!value.is_empty()).then_some(value)));
                                    }>
                                    <option value="" prop:selected=move || chosen_version().is_none()>{move || bt().no_version}</option>
                                    {move || {
                                        let chosen = chosen_version();
                                        version_options().into_iter().map(|(id, name)| {
                                            let selected = chosen.as_ref() == Some(&id);
                                            view! { <option value=id prop:selected=selected>{name}</option> }
                                        }).collect_view()
                                    }}
                                </select>
                                {move || field_error(EditField::Version).map(|error| view! {
                                    <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                                })}
                            </div>
                        })}
                        <div class="field">
                            <label class="label" for="edit-blocker">{move || bt().blocked_by}</label>
                            {move || {
                                let chosen = chosen_blockers.get();
                                (!chosen.is_empty()).then(|| view! {
                                    <ul class="blockers">
                                        {chosen.into_iter().map(|blocker| {
                                            let id = blocker.id.clone();
                                            let key = blocker.key.clone();
                                            view! {
                                                <li>
                                                    <span class="key">{blocker.key}</span>
                                                    <span class="blocker-title">{blocker.title}</span>
                                                    <button class="btn second small" type="button" disabled=sending
                                                        aria-label=move || around(bt().remove_blocker, &key)
                                                        on:click=move |_| store.send(Msg::IssueBlockerRemoved(id.clone()))>
                                                        {move || bt().remove}
                                                    </button>
                                                </li>
                                            }
                                        }).collect_view()}
                                    </ul>
                                })
                            }}
                            <select id="edit-blocker" class="input" disabled=sending
                                aria-invalid=move || field_error(EditField::Blockers).is_some().to_string()
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    if !value.is_empty() {
                                        store.send(Msg::IssueBlockerAdded(IssueId(value)));
                                    }
                                }>
                                <option value="">{move || bt().add_blocker}</option>
                                {move || blocker_options.get().into_iter().map(|option| view! {
                                    <option value=option.id.0>{format!("{} · {}", option.key, option.title)}</option>
                                }).collect_view()}
                            </select>
                            <p class="help">{move || bt().blocked_by_help}</p>
                            {move || field_error(EditField::Blockers).map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                            })}
                        </div>
                        <div class="field">
                            <label class="label" for="edit-labels">{move || bt().labels}</label>
                            <input id="edit-labels" class="input" autocomplete="off" readonly=sending
                                aria-invalid=move || field_error(EditField::Labels).is_some().to_string()
                                prop:value=move || labels.clone()
                                on:input=move |ev| store.send(Msg::IssueLabelsTyped(event_target_value(&ev)))/>
                            <p class="help">{move || bt().labels_help}</p>
                            {move || field_error(EditField::Labels).map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                            })}
                        </div>
                        <div class="field">
                            <label class="label" for="edit-start">{move || bt().start_date}</label>
                            <input id="edit-start" class="input" type="date" readonly=sending
                                aria-invalid=move || field_error(EditField::Dates).is_some().to_string()
                                prop:value=move || start_date.clone()
                                on:input=move |ev| store.send(Msg::IssueStartDateTyped(event_target_value(&ev)))/>
                        </div>
                        <div class="field">
                            <label class="label" for="edit-due">{move || bt().due_date}</label>
                            <input id="edit-due" class="input" type="date" readonly=sending
                                prop:value=move || due_date.clone()
                                on:input=move |ev| store.send(Msg::IssueDueDateTyped(event_target_value(&ev)))/>
                            {move || field_error(EditField::Dates).map(|error| view! {
                                <p class="err"><i class="dot sm signal"></i>{edit_error_text(error)}</p>
                            })}
                        </div>
                        {move || notice().map(|notice| match notice {
                            IssueEditNotice::ChangedMeanwhile => view! {
                                <NoticeBox notice=move || bt().edit_changed_meanwhile dot="dot signal"/>
                            }.into_any(),
                            IssueEditNotice::NotAllowed => view! {
                                <NoticeBox notice=move || t().unexpected dot="dot signal"/>
                            }.into_any(),
                            IssueEditNotice::Unreachable => view! {
                                <NoticeBox notice=move || bt().edit_unreachable dot="dot signal"/>
                            }.into_any(),
                            IssueEditNotice::Failed(failure) => view! {
                                <FailureNotice failure=failure/>
                            }.into_any(),
                        })}
                    </form>
                    }.into_any()
                })}
            </div>
            <div class="dlg-foot">
                {move || if form().is_some() {
                    view! {
                        <button class="btn second" type="button" disabled=sending
                            on:click=move |_| store.send(Msg::IssueEditCancelled)>{move || t().cancel}</button>
                        <button class="btn go" type="button" aria-disabled=sending().to_string()
                            on:click=move |_| store.send(Msg::IssueEditSubmitted)>
                            {move || if sending() {
                                view! { <Spinner/> {move || bt().saving} }.into_any()
                            } else {
                                {move || bt().save_changes}.into_any()
                            }}
                        </button>
                    }.into_any()
                } else {
                    view! {
                        {move || writable().then(|| if confirming() {
                            // The confirmation of a deletion (E4-8, D48).
                            view! {
                                <button class="btn second" type="button" disabled=deleting
                                    on:click=move |_| store.send(Msg::IssueDeleteCancelled)>{move || t().cancel}</button>
                                <button class="btn go delete-issue" type="button" aria-disabled=deleting().to_string()
                                    on:click=move |_| store.send(Msg::IssueDeleteConfirmed)>
                                    {move || if deleting() {
                                        view! { <Spinner/> {move || bt().deleting} }.into_any()
                                    } else {
                                        {move || bt().delete_confirm_button}.into_any()
                                    }}
                                </button>
                            }.into_any()
                        } else {
                            view! {
                                <button class="btn second delete-issue" type="button"
                                    on:click=move |_| store.send(Msg::IssueDeletePressed)>{move || bt().delete}</button>
                                <button class="btn go" type="button"
                                    on:click=move |_| store.send(Msg::IssueEditPressed)>{move || bt().edit}</button>
                            }.into_any()
                        })}
                    }.into_any()
                }}
            </div>
        </Modal>
    }
}

/// The name of an account in the project: a member's, or one that says the
/// account is no longer visible (D49), never its identifier.
pub(super) fn account_name(
    members: &[ProjectMember],
    account: &AccountId,
    unknown: &str,
) -> String {
    members
        .iter()
        .find(|member| member.account_id == *account)
        .map_or_else(|| unknown.to_owned(), |member| member.username.clone())
}

/// Who an issue may be assigned to: whoever may write in the project, and
/// who has it now even if they no longer may, so that the field says so
/// instead of looking empty (E4-2).
fn assignee_options(
    members: Vec<ProjectMember>,
    current: Option<&AccountId>,
    unknown: &str,
) -> Vec<(String, String)> {
    let mut options: Vec<(String, String)> = members
        .into_iter()
        .filter(|member| {
            member.role != ProjectRole::ReadOnly || Some(&member.account_id) == current
        })
        .map(|member| (member.account_id.0, member.username))
        .collect();
    if let Some(current) = current
        && options.iter().all(|(id, _)| *id != current.0)
    {
        options.push((current.0.clone(), unknown.to_owned()));
    }
    options
}

#[cfg(test)]
mod tests {
    use ceiba_ui::Language;
    use ceiba_ui::gateway::{AccountId, IssueHistoryEntry, IssueHistoryKind};

    use super::{
        ARM, EDGE, EdgeScroll, ProjectMember, ProjectRole, STEP, SprintLabel, account_name,
        assignee_options, history_sentence, sprint_text,
    };
    use crate::texts;

    // A board from x = 16 to x = 374, as on a phone 390 px wide.
    const LEFT: f64 = 16.0;
    const RIGHT: f64 = 374.0;

    /// The scroll of each pointer position of a drag that starts at the
    /// first one.
    fn drag(path: &[f64]) -> Vec<f64> {
        let mut edges = EdgeScroll::new(path[0]);
        path.iter()
            .map(|at| edges.scroll(*at, LEFT, RIGHT))
            .collect()
    }

    #[test]
    fn a_drag_that_starts_next_to_an_edge_does_not_scroll_by_itself() {
        // The finger lands on the key of a card, inside the left edge (D58).
        let start = LEFT + 20.0;
        assert_eq!(
            drag(&[start, start - ARM + 1.0, start + 10.0]),
            [0.0, 0.0, 0.0]
        );
        let start = RIGHT - 20.0;
        assert_eq!(drag(&[start, start - 5.0, start + 5.0]), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn moving_toward_an_edge_scrolls_that_way() {
        let start = LEFT + 20.0;
        assert_eq!(drag(&[start, start - ARM]), [0.0, -STEP]);
        let start = RIGHT - 20.0;
        assert_eq!(drag(&[start, start + ARM]), [0.0, STEP]);
    }

    #[test]
    fn from_the_middle_the_edges_scroll_as_before() {
        let start = (LEFT + RIGHT) / 2.0;
        assert_eq!(
            drag(&[
                start,
                LEFT + EDGE - 1.0,
                RIGHT - EDGE + 1.0,
                LEFT + EDGE + 1.0,
                RIGHT - EDGE - 1.0,
            ]),
            [0.0, -STEP, STEP, 0.0, 0.0]
        );
    }

    #[test]
    fn the_opposite_edge_scrolls_at_once() {
        let start = LEFT + 20.0;
        assert_eq!(drag(&[start, RIGHT - EDGE + 1.0]), [0.0, STEP]);
    }

    #[test]
    fn coming_back_to_the_edge_it_started_at_scrolls_anywhere_in_it() {
        // Started inside the left edge, moved away and came back to where
        // it started: the edge is armed.
        let start = LEFT + 20.0;
        assert_eq!(
            drag(&[start, LEFT + EDGE + 10.0, start, LEFT + EDGE - 1.0]),
            [0.0, 0.0, -STEP, -STEP]
        );
    }

    #[test]
    fn a_drag_that_starts_at_the_very_edge_can_still_scroll_toward_it() {
        // A row held in the last pixels of a phone's window (D58): it can
        // never move 16 px further down, but once it moves up out of the
        // edge and back down, the page scrolls.
        let start = RIGHT - 5.0;
        assert_eq!(
            drag(&[start, RIGHT - 1.0, RIGHT - EDGE - 10.0, RIGHT - 5.0]),
            [0.0, 0.0, 0.0, STEP]
        );
    }

    const PARENT_ID: &str = "0193a9a0-0000-7000-8000-000000000002";
    const VERSION_ID: &str = "0193a9a0-0000-7000-8000-000000000004";

    fn entry(kind: IssueHistoryKind) -> IssueHistoryEntry {
        IssueHistoryEntry {
            id: "event".to_owned(),
            kind,
            actor: AccountId("lucia".to_owned()),
            occurred_at: "2026-11-24T15:00:00Z".to_owned(),
            title: None,
            issue_type: None,
            field: None,
            old_value: None,
            new_value: None,
            from_status_name: None,
            to_status_name: None,
            comment_id: None,
            file_name: None,
        }
    }

    fn changed(field: &str, old: Option<&str>, new: Option<&str>) -> IssueHistoryEntry {
        IssueHistoryEntry {
            field: Some(field.to_owned()),
            old_value: old.map(str::to_owned),
            new_value: new.map(str::to_owned),
            ..entry(IssueHistoryKind::FieldChanged)
        }
    }

    /// The sentence as the panel shows it, with «lucia» and «pedro» as the
    /// known members and PC-2 as the only issue on the board.
    fn sentence(language: Language, entry: &IssueHistoryEntry) -> String {
        let name_of = |account: &AccountId| match account.0.as_str() {
            "lucia" => "lucia.m".to_owned(),
            "pedro" => "pedro.r".to_owned(),
            _ => texts::of(language).board.unknown_account.to_owned(),
        };
        let issue_label =
            |id: &str| (id == PARENT_ID).then(|| "PC-2 · Acceso a la aplicación".to_owned());
        let sprint_label = |_: &str| None;
        history_sentence(
            entry,
            &texts::of(language).board,
            &name_of,
            &issue_label,
            &sprint_label,
            &|id| (id == VERSION_ID).then(|| "1.0".to_owned()),
        )
    }

    #[test]
    fn each_kind_of_entry_reads_as_its_sentence() {
        let spanish = |entry: &IssueHistoryEntry| sentence(Language::Spanish, entry);
        assert_eq!(
            spanish(&entry(IssueHistoryKind::Created)),
            "lucia.m creó la tarea"
        );
        assert_eq!(
            spanish(&changed("title", Some("Antes"), Some("Después"))),
            "lucia.m cambió título: Antes → Después"
        );
        assert_eq!(
            spanish(&changed("description", None, None)),
            "lucia.m cambió la descripción"
        );
        assert_eq!(
            spanish(&changed("priority", None, Some("high"))),
            "lucia.m cambió prioridad: (vacío) → Alta"
        );
        assert_eq!(
            spanish(&changed("assignee", Some("desconocida"), Some("pedro"))),
            "lucia.m cambió asignado: Cuenta desconocida → pedro.r"
        );
        assert_eq!(
            spanish(&changed(
                "parent",
                Some(PARENT_ID),
                Some("0193a9a0-0000-7000-8000-000000000009")
            )),
            "lucia.m cambió padre: PC-2 · Acceso a la aplicación → una tarea que ya no se ve"
        );
        assert_eq!(
            spanish(&changed("due_date", None, Some("2026-12-31"))),
            "lucia.m cambió vencimiento: (vacío) → 2026-12-31"
        );
        assert_eq!(
            spanish(&IssueHistoryEntry {
                from_status_name: Some("Por hacer".to_owned()),
                to_status_name: Some("En curso".to_owned()),
                ..entry(IssueHistoryKind::Transitioned)
            }),
            "lucia.m movió la tarea de Por hacer a En curso"
        );
        assert_eq!(
            spanish(&entry(IssueHistoryKind::Commented)),
            "lucia.m comentó"
        );
        for (kind, said) in [
            (IssueHistoryKind::Attached, "adjuntó"),
            (IssueHistoryKind::Detached, "quitó el archivo"),
        ] {
            let of_a_file = IssueHistoryEntry {
                file_name: Some("notas.txt".to_owned()),
                ..entry(kind)
            };
            assert_eq!(spanish(&of_a_file), format!("lucia.m {said} notas.txt"));
        }
        assert_eq!(
            sentence(Language::English, &changed("parent", None, Some(PARENT_ID))),
            "lucia.m changed parent: (empty) → PC-2 · Acceso a la aplicación"
        );
        // A version by its name, or an ellipsis if the list read does not
        // have it (E7-1, D84).
        assert_eq!(
            spanish(&changed("version", None, Some(VERSION_ID))),
            "lucia.m cambió versión: (vacío) → 1.0"
        );
        assert_eq!(
            spanish(&changed("version", Some(PARENT_ID), None)),
            "lucia.m cambió versión: … → (vacío)"
        );
    }

    #[test]
    fn a_change_of_sprint_names_the_sprints() {
        // A sprint of the list by its name; one the list read does not have
        // was closed; while the list is unknown nothing is said (E6-2, D55).
        let sprint = "0193a9a0-0000-7000-8000-000000000003";
        let closed = "0193a9a0-0000-7000-8000-000000000009";
        let name_of = |_: &AccountId| "lucia.m".to_owned();
        let board = &texts::of(Language::Spanish).board;
        let no_issue = |_: &str| None;
        let no_version = |_: &str| None;
        let listed = |id: &str| {
            let label = if id == sprint {
                SprintLabel::Listed("PC Sprint 2")
            } else {
                SprintLabel::Closed
            };
            sprint_text(label, board)
        };
        let unknown = |_: &str| sprint_text(SprintLabel::Unknown, board);
        let spanish = |entry: &IssueHistoryEntry| {
            history_sentence(entry, board, &name_of, &no_issue, &listed, &no_version)
        };
        assert_eq!(
            spanish(&changed("sprint", None, Some(sprint))),
            "lucia.m cambió sprint: (vacío) → PC Sprint 2"
        );
        assert_eq!(
            spanish(&changed("sprint", Some(closed), None)),
            "lucia.m cambió sprint: Sprint cerrado → (vacío)"
        );
        assert_eq!(
            history_sentence(
                &changed("sprint", Some(sprint), None),
                board,
                &name_of,
                &no_issue,
                &unknown,
                &no_version
            ),
            "lucia.m cambió sprint: … → (vacío)"
        );
    }

    #[test]
    fn markup_written_by_a_person_stays_literal_text() {
        assert_eq!(
            sentence(
                Language::Spanish,
                &changed("title", Some("Antes"), Some("<img src=x onerror=alert(1)>"))
            ),
            "lucia.m cambió título: Antes → <img src=x onerror=alert(1)>"
        );
    }

    #[test]
    fn who_left_the_project_is_never_shown_by_their_identifier() {
        let members = [ProjectMember {
            account_id: AccountId("lucia".to_owned()),
            username: "lucia.x".to_owned(),
            role: ProjectRole::Admin,
        }];
        let name =
            |id: &str| account_name(&members, &AccountId(id.to_owned()), "Cuenta desconocida");
        assert_eq!(name("lucia"), "lucia.x");
        assert_eq!(name("pedro"), "Cuenta desconocida");
    }

    #[test]
    fn who_has_the_issue_is_offered_even_if_they_no_longer_may_write() {
        let member = |id: &str, role| ProjectMember {
            account_id: AccountId(id.to_owned()),
            username: format!("{id}.x"),
            role,
        };
        let members = || {
            vec![
                member("lucia", ProjectRole::Admin),
                member("sara", ProjectRole::ReadOnly),
            ]
        };
        let offered = |current: Option<&str>| {
            let current = current.map(|id| AccountId(id.to_owned()));
            assignee_options(members(), current.as_ref(), "Cuenta desconocida")
                .into_iter()
                .map(|(id, name)| format!("{id}: {name}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(offered(None), ["lucia: lucia.x"]);
        assert_eq!(offered(Some("lucia")), ["lucia: lucia.x"]);
        assert_eq!(offered(Some("sara")), ["lucia: lucia.x", "sara: sara.x"]);
        assert_eq!(
            offered(Some("pedro")),
            ["lucia: lucia.x", "pedro: Cuenta desconocida"]
        );
    }
}
