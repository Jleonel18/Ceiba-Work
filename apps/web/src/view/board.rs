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

use ceiba_ui::Msg;
use ceiba_ui::gateway::{BoardStatus, StatusGroup, StatusId};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::{BoardNotice, StatusNameError};
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::dialogs::{CloseButton, Modal};
use super::organization::ConfirmFoot;
use super::{NoticeBox, PlusIcon, Spinner, TextNotice, focus, focus_first_item, menu_keys, store};
use crate::texts::{self, BoardTexts};

const GROUPS: [StatusGroup; 3] = [
    StatusGroup::ToDo,
    StatusGroup::InProgress,
    StatusGroup::Done,
];

/// How long a finger holds the handle before the column lifts (D39), so
/// that a touch never starts a drag by accident.
const HOLD: Duration = Duration::from_millis(220);

/// How close to the edge of the board the pointer must be to scroll it
/// while dragging, and how far each move scrolls it.
const EDGE: f64 = 48.0;
const STEP: f64 = 14.0;

fn bt() -> &'static BoardTexts {
    &store().texts().board
}

fn around(pair: (&str, &str), value: &str) -> String {
    format!("{}{value}{}", pair.0, pair.1)
}

/// A drag of a column on its way.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Drag {
    status: StatusId,
    pointer: i32,
    /// Where it would land: before this column, or at the end (`None`).
    before: Option<StatusId>,
}

/// The state of a drag shared by the columns of one board.
#[derive(Clone, Copy)]
struct Dragging {
    drag: RwSignal<Option<Drag>>,
    /// A finger holding a handle, waiting for [`HOLD`].
    hold: StoredValue<Option<TimeoutHandle>>,
}

impl Dragging {
    fn new() -> Self {
        Self {
            drag: RwSignal::new(None),
            hold: StoredValue::new(None),
        }
    }

    fn cancel_hold(self) {
        if let Some(handle) = self.hold.try_update_value(Option::take).flatten() {
            handle.clear();
        }
    }

    fn start(self, status: StatusId, pointer: i32, handle: &web_sys::Element) {
        let _ = handle.set_pointer_capture(pointer);
        self.drag.set(Some(Drag {
            before: Some(status.clone()),
            status,
            pointer,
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
        let bounds = board.get_bounding_client_rect();
        if x < bounds.left() + EDGE {
            board.scroll_by_with_x_and_y(-STEP, 0.0);
        } else if x > bounds.right() - EDGE {
            board.scroll_by_with_x_and_y(STEP, 0.0);
        }
        let Ok(columns) = board.query_selector_all(".kcol[data-status]") else {
            return;
        };
        let mut before = None;
        for index in 0..columns.length() {
            let Some(column) = columns
                .item(index)
                .and_then(|node| node.dyn_into::<web_sys::Element>().ok())
            else {
                continue;
            };
            let rect = column.get_bounding_client_rect();
            if x < rect.left() + rect.width() / 2.0 {
                before = column.get_attribute("data-status").map(StatusId);
                break;
            }
        }
        if drag.before != before {
            drag.before = before;
            self.drag.set(Some(drag));
        }
    }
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
    let notice = move || {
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
                            .columns()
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
            BoardNotice::HasIssues | BoardNotice::Retiring => view! {
                <div class="notice-row">
                    <NoticeBox
                        notice=move || if notice == BoardNotice::HasIssues { bt().has_issues } else { bt().retiring_notice }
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
            BoardNotice::Unreachable | BoardNotice::Unexpected => view! {
                <div class="notice-row">
                    <NoticeBox notice=move || t().unexpected dot="dot signal"/>
                    {can_retry.then(|| view! {
                        <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                            {move || t().retry}
                        </button>
                    })}
                </div>
            }
            .into_any(),
        })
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
            <p class="mode">{move || bt().mode.0}<b>{move || bt().mode.1}</b>{move || bt().mode.2}</p>
        </div>
        <div class="status" role="status">{notice}</div>
        {body}
        <RemoveColumnDialog/>
    }
}

#[component]
fn Columns() -> impl IntoView {
    let store = store();
    let dragging = Dragging::new();
    let configures = Memo::new(move |_| store.project(|page| page.configures()));
    let configures = move || configures.get();
    // Only a change of the columns draws them again: a column keeps its
    // element (and a drag its pointer) while anything else changes.
    let columns = Memo::new(move |_| store.project(|page| page.board().columns().to_vec()));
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
        <div class="kanban" role="list" aria-label=move || bt().columns_label class:dragging=move || dragging.drag.with(Option::is_some)>
            <For
                each=move || columns.get()
                key=|column| (column.id.clone(), column.name.clone(), column.group, column.retiring)
                children=move |column| view! { <Column column=column dragging=dragging/> }
            />
            {move || configures().then(|| view! { <AddColumn end=drop_at_end/> })}
        </div>
    }
}

#[component]
fn Column(column: BoardStatus, dragging: Dragging) -> impl IntoView {
    let store = store();
    let id = column.id.clone();
    let name = column.name.clone();
    let group = column.group;
    // Being removed (D42): part of the key, so the column is drawn again
    // when it changes.
    let retiring = column.retiring;
    // Memos: the header is drawn again only when what it shows changes,
    // never on a keystroke (the field would lose the focus).
    let configures = Memo::new(move |_| store.project(|page| page.configures()));
    let configures = move || configures.get();
    let is_default = {
        let id = id.clone();
        let memo = Memo::new(move |_| store.project(|page| page.board().is_default_done(&id)));
        move || memo.get()
    };
    let renaming = {
        let id = id.clone();
        let memo = Memo::new(move |_| {
            store.project(|page| {
                page.board()
                    .renaming()
                    .is_some_and(|renaming| *renaming.status() == id)
            })
        });
        move || memo.get()
    };
    let menu_open = {
        let id = id.clone();
        let memo = Memo::new(move |_| store.project(|page| page.board().menu() == Some(&id)));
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
            if renaming() {
                return view! { <RenameHeader name=name.clone()/> }.into_any();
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
        move || {
            menu_open().then(|| {
                if retiring {
                    view! { <RetiringMenu status=id.clone() name=name.clone()/> }.into_any()
                } else {
                    view! { <ColumnMenu status=id.clone() name=name.clone() group=group/> }
                        .into_any()
                }
            })
        }
    };
    let label = if retiring {
        format!("{name} · {}", bt().retiring)
    } else {
        name.clone()
    };
    view! {
        <section class="kcol" role="listitem" data-status=id.0.clone() aria-label=label
            class:retiring=retiring
            class:editing=renaming
            class:lifted=lifted
            class:drop-before=drop_before>
            <div class="kcol-head">{header}</div>
            <div class="kcol-body"><div class="kcol-empty">{move || bt().no_issues}</div></div>
            {menu}
        </section>
    }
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
                if store.peek_project(|page| page.board().menu().is_some()) {
                    store.send(Msg::ColumnMenuClosed);
                }
                if ev.pointer_type() == "touch" {
                    let status = status.clone();
                    let timer = set_timeout_with_handle(
                        move || {
                            dragging.hold.set_value(None);
                            dragging.start(status, pointer, &handle);
                        },
                        HOLD,
                    )
                    .ok();
                    dragging.hold.set_value(timer);
                } else {
                    ev.prevent_default();
                    dragging.start(status.clone(), pointer, &handle);
                }
            }
            on:pointermove=move |ev: ev::PointerEvent| {
                if dragging.drag.with_untracked(|drag| drag.as_ref().is_some_and(|drag| drag.pointer == ev.pointer_id())) {
                    ev.prevent_default();
                    dragging.follow(f64::from(ev.client_x()));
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

fn menu_icon(path: &'static str) -> impl IntoView {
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
    let selector = format!(".kcol[data-status=\"{}\"] .more", status.0);
    request_animation_frame(move || focus(&selector));
}

#[component]
fn ColumnMenu(status: StatusId, name: String, group: StatusGroup) -> impl IntoView {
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
            <hr/>
            <button type="button" role="menuitem" aria-disabled=(!can_left).to_string()
                on:click=move |_| send_if(can_left, Msg::MoveLeftPressed(left.clone()))>
                {menu_icon("M10 3 5 8l5 5")}{move || bt().move_left}
            </button>
            <button type="button" role="menuitem" aria-disabled=(!can_right).to_string()
                on:click=move |_| send_if(can_right, Msg::MoveRightPressed(right.clone()))>
                {menu_icon("m6 3 5 5-5 5")}{move || bt().move_right}
            </button>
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
    let name = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .removing()
                .map(|removing| removing.name().to_owned())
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
        name.get().map(|name| view! {
            <Modal title_id="column-title" help_id="column-help">
                <form class="confirm" novalidate on:submit=move |ev: ev::SubmitEvent| {
                    ev.prevent_default();
                    store.send(Msg::DialogConfirmed);
                }>
                    <div class="dlg-head">
                        <div>
                            <h2 id="column-title">{around(bt().remove_title, &name)}</h2>
                            <p id="column-help">{move || bt().remove_help}</p>
                        </div>
                        <CloseButton/>
                    </div>
                    <div class="dlg-body"><p class="lead">
                        {move || bt().remove_lead.0}<b>{move || bt().remove_lead.1}</b>{move || bt().remove_lead.2}
                    </p></div>
                    <ConfirmFoot label=move || bt().remove sending=sending/>
                </form>
            </Modal>
        })
    }
}
