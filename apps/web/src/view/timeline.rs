//! The timeline of a project (E7-3, D77): its issues as bars in time, the
//! epics first with their children below, over the days of its sprints.
//!
//! Whoever writes moves a bar by dragging it, stretches it by its ends and
//! draws one on a row without dates: a mouse or a pen once it moves a few
//! pixels, a finger once it holds for [`HOLD`]; Escape puts it back. From
//! the keyboard, the arrows move the bar in focus, with Shift its end, and
//! Enter saves. A click on a bar or a title opens the panel of the issue.

use std::collections::HashMap;

use ceiba_ui::Msg;
use ceiba_ui::gateway::{IssueId, Sprint, SprintState, StatusGroup};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::timeline::{
    BarSource, Day, Progress, TimelineLink, TimelineNotice, TimelineRow, Zoom, sprint_days,
};
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::board::{
    EdgeScroll, HOLD, IssuePanelDialog, SLOP, TOUCH_SLOP, around, board_notice, bt, card_box,
    menu_icon, type_name,
};
use super::{FailureNotice, NoticeBox, store};
use crate::store::Store;
use crate::texts::TimelineTexts;
use crate::time;

fn tt() -> &'static TimelineTexts {
    &store().texts().timeline
}

/// How wide a day is, in pixels.
fn day_width(zoom: Zoom) -> f64 {
    match zoom {
        Zoom::Weeks => 24.0,
        Zoom::Months => 8.0,
        Zoom::Quarters => 3.0,
    }
}

/// The pixels the calendar takes at least, so that it fills the window.
const AT_LEAST: f64 = 1600.0;

/// The days drawn at a zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Calendar {
    start: Day,
    /// How many days it has.
    days: i32,
    zoom: Zoom,
}

impl Calendar {
    /// The days from `first` to `last` with some room around them, from
    /// the start of a week or a month.
    fn of(first: Day, last: Day, zoom: Zoom) -> Self {
        let room = match zoom {
            Zoom::Weeks => 14,
            Zoom::Months => 31,
            Zoom::Quarters => 92,
        };
        let start = first.plus(-room);
        let start = match zoom {
            Zoom::Weeks => start.monday(),
            Zoom::Months | Zoom::Quarters => start.month_start(),
        };
        // Never more than a few thousand: the days come within reach of
        // today (D77).
        #[allow(clippy::cast_possible_truncation)]
        let fill = (AT_LEAST / day_width(zoom)).ceil() as i32;
        Self {
            start,
            days: (last.plus(room).since(start) + 1).max(fill),
            zoom,
        }
    }

    fn width(self) -> f64 {
        f64::from(self.days) * day_width(self.zoom)
    }

    /// Where the days from `start` to `end`, both included, are drawn:
    /// the distance from the left and the width. None out of the calendar.
    fn place(self, start: Day, end: Day) -> Option<(f64, f64)> {
        let from = start.since(self.start).max(0);
        let to = end.since(self.start).saturating_add(1).min(self.days);
        (from < to).then(|| {
            let day = day_width(self.zoom);
            (f64::from(from) * day, f64::from(to - from) * day)
        })
    }
}

/// A stretch of the scale above the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Week,
    Month,
    Quarter,
    Year,
}

impl Unit {
    /// The first day of the stretch `day` is in.
    fn start(self, day: Day) -> Day {
        match self {
            Self::Week => day.monday(),
            Self::Month => day.month_start(),
            Self::Quarter => {
                let (year, month, _) = day.date();
                Day::of(year, (month - 1) / 3 * 3 + 1, 1).unwrap_or(day)
            }
            Self::Year => Day::of(day.date().0, 1, 1).unwrap_or(day),
        }
    }

    /// The first day of the next one.
    fn next(self, start: Day) -> Day {
        match self {
            Self::Week => start.plus(7),
            Self::Month => start.next_month(),
            Self::Quarter => self.start(start.plus(100)),
            Self::Year => self.start(start.plus(370)),
        }
    }
}

/// The large and the small units of the scale at a zoom.
fn units(zoom: Zoom) -> (Unit, Unit) {
    match zoom {
        Zoom::Weeks => (Unit::Month, Unit::Week),
        Zoom::Months => (Unit::Year, Unit::Month),
        Zoom::Quarters => (Unit::Year, Unit::Quarter),
    }
}

/// The stretches of `unit` over the calendar, each with its first day:
/// the first and the last may be cut.
fn stretches(calendar: Calendar, unit: Unit) -> Vec<(Day, f64, f64)> {
    let end = calendar.start.plus(calendar.days);
    let mut found = Vec::new();
    let mut at = unit.start(calendar.start);
    while at < end {
        let next = unit.next(at);
        if next <= at {
            break;
        }
        if let Some((left, width)) = calendar.place(at, next.plus(-1)) {
            found.push((at, left, width));
        }
        at = next;
    }
    found
}

/// What a drag does to a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grip {
    /// Moves both ends.
    Whole,
    Start,
    End,
    /// Draws a bar on a row without one.
    Draw,
}

/// The days of a bar that took `from` once its grip moved `by` days.
fn stretched(from: (Day, Day), grip: Grip, by: i32) -> (Day, Day) {
    let (start, end) = from;
    match grip {
        Grip::Whole => (start.plus(by), end.plus(by)),
        Grip::Start => (start.plus(by).min(end), end),
        Grip::End => (start, end.plus(by).max(start)),
        Grip::Draw => (start.min(start.plus(by)), start.max(start.plus(by))),
    }
}

/// Days not saved yet, of a bar being dragged or moved with the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Draft {
    issue: IssueId,
    start: Day,
    end: Day,
}

/// A drag of a bar on its way.
#[derive(Debug, Clone, PartialEq)]
struct BarDrag {
    issue: IssueId,
    pointer: i32,
    grip: Grip,
    from: (Day, Day),
    /// Where the pointer pressed, along the whole calendar.
    pressed_at: f64,
    /// The edges of the timeline that may scroll it.
    edges: EdgeScroll,
}

/// A bar pressed that has not lifted yet: a mouse or a pen until it moves
/// [`SLOP`], a finger until it holds [`HOLD`].
#[derive(Debug, Clone)]
struct Press {
    issue: IssueId,
    pointer: i32,
    grip: Grip,
    from: (Day, Day),
    pressed_at: f64,
    x: f64,
    y: f64,
    now_x: f64,
    touch: bool,
}

/// What the rows of the timeline share.
#[derive(Clone, Copy)]
struct Bars {
    /// Taken once: the timer of [`HOLD`] and the listener of Escape run
    /// outside the components, where the context is out of reach.
    store: Store,
    calendar: Memo<Calendar>,
    /// The element that scrolls.
    frame: NodeRef<leptos::html::Div>,
    draft: RwSignal<Option<Draft>>,
    drag: StoredValue<Option<BarDrag>>,
    press: StoredValue<Option<Press>>,
    hold: StoredValue<Option<TimeoutHandle>>,
    /// The click that follows a drag is not a click: it opens no panel.
    swallow_click: StoredValue<bool>,
    /// The pointer pressed on a bar. The track captures it, so the click
    /// that follows is given to the track and not to the bar.
    on_bar: StoredValue<bool>,
}

impl Bars {
    fn scrolled(self) -> f64 {
        self.frame
            .get_untracked()
            .map_or(0.0, |frame| f64::from(frame.scroll_left()))
    }

    fn may_move(self) -> bool {
        self.store.peek_project(|page| page.can_move_bars())
    }

    fn draft_of(self, issue: &IssueId) -> Option<(Day, Day)> {
        self.draft.with(|draft| {
            draft
                .as_ref()
                .filter(|draft| draft.issue == *issue)
                .map(|draft| (draft.start, draft.end))
        })
    }

    fn is_busy(self) -> bool {
        self.drag.try_with_value(Option::is_some).unwrap_or(false)
            || self.press.try_with_value(Option::is_some).unwrap_or(false)
    }

    fn holds(self, issue: &IssueId) -> bool {
        self.drag
            .try_with_value(|drag| drag.as_ref().is_some_and(|drag| drag.issue == *issue))
            .unwrap_or(false)
            || self
                .press
                .try_with_value(|press| press.as_ref().is_some_and(|press| press.issue == *issue))
                .unwrap_or(false)
    }

    fn forget_press(self) {
        self.press.try_set_value(None);
        if let Some(handle) = self.hold.try_update_value(Option::take).flatten() {
            handle.clear();
        }
    }

    /// A pointer pressed on the track of a row: on its bar, it may move it
    /// or stretch it; on a row without dates, draw it.
    fn pressed(self, ev: &ev::PointerEvent, issue: IssueId, bar: Option<(Day, Day)>) {
        self.forget_press();
        self.swallow_click.set_value(false);
        self.on_bar.set_value(grip_at(ev.target()).is_some());
        if ev.button() != 0 || self.drag.with_value(Option::is_some) || !self.may_move() {
            return;
        }
        let Some(track) = ev
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let x = f64::from(ev.client_x());
        let (grip, from) = match (grip_at(ev.target()), bar) {
            (Some(grip), Some(days)) => (grip, days),
            (_, None) => {
                let calendar = self.calendar.get_untracked();
                let along = x - track.get_bounding_client_rect().left();
                let day = calendar
                    .start
                    .plus(whole_days(along, day_width(calendar.zoom)));
                (Grip::Draw, (day, day))
            }
            // Beside a bar there is nothing to grab.
            (None, Some(_)) => return,
        };
        let press = Press {
            issue,
            pointer: ev.pointer_id(),
            grip,
            from,
            pressed_at: x + self.scrolled(),
            x,
            y: f64::from(ev.client_y()),
            now_x: x,
            touch: ev.pointer_type() == "touch",
        };
        let touch = press.touch;
        self.press.set_value(Some(press));
        if !touch {
            let _ = track.set_pointer_capture(ev.pointer_id());
            return;
        }
        let timer = set_timeout_with_handle(
            move || {
                self.hold.set_value(None);
                let Some(press) = self.press.try_update_value(Option::take).flatten() else {
                    return;
                };
                if self.may_move() {
                    let x = press.now_x;
                    self.start(press, &track, x);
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
            .with_value(|drag| drag.as_ref().is_some_and(|drag| drag.pointer == pointer))
        {
            ev.prevent_default();
            self.follow(x);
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
            // The finger moved before the hold: the timeline scrolls.
            if distance > TOUCH_SLOP {
                self.forget_press();
            } else {
                self.press.update_value(|held| {
                    if let Some(held) = held {
                        held.now_x = x;
                    }
                });
            }
        } else if distance >= SLOP {
            self.forget_press();
            let Some(track) = ev
                .current_target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            ev.prevent_default();
            self.start(press, &track, x);
        }
    }

    fn start(self, press: Press, track: &web_sys::Element, x: f64) {
        let _ = track.set_pointer_capture(press.pointer);
        self.swallow_click.set_value(true);
        self.drag.set_value(Some(BarDrag {
            issue: press.issue,
            pointer: press.pointer,
            grip: press.grip,
            from: press.from,
            pressed_at: press.pressed_at,
            edges: EdgeScroll::new(x),
        }));
        self.follow(x);
    }

    /// Follows the pointer day by day; the timeline scrolls near its edges.
    fn follow(self, x: f64) {
        let Some(mut drag) = self.drag.get_value() else {
            return;
        };
        if let Some(frame) = self.frame.get_untracked() {
            let rect = frame.get_bounding_client_rect();
            // The names stay over the left of the timeline.
            let names = frame
                .query_selector(".tl-corner")
                .ok()
                .flatten()
                .map_or(0.0, |names| names.get_bounding_client_rect().width());
            let step = drag.edges.scroll(x, rect.left() + names, rect.right());
            #[allow(clippy::cast_possible_truncation)]
            if step != 0.0 {
                frame.set_scroll_left(frame.scroll_left() + step as i32);
            }
        }
        let day = day_width(self.calendar.get_untracked().zoom);
        let moved = x + self.scrolled() - drag.pressed_at;
        let by = match drag.grip {
            // From the day pressed to the day under the pointer.
            Grip::Draw => {
                let start = f64::from(drag.from.0.since(self.calendar.get_untracked().start)) * day;
                let within = self.track_offset(&drag, start);
                whole_days(within + moved, day)
            }
            _ => whole_days(moved + day / 2.0, day),
        };
        let (start, end) = stretched(drag.from, drag.grip, by);
        let draft = Draft {
            issue: drag.issue.clone(),
            start,
            end,
        };
        self.drag.set_value(Some(drag));
        if self
            .draft
            .with_untracked(|now| now.as_ref() != Some(&draft))
        {
            self.draft.set(Some(draft));
        }
    }

    /// How far into its day the pointer pressed.
    fn track_offset(self, drag: &BarDrag, day_starts: f64) -> f64 {
        let Some(frame) = self.frame.get_untracked() else {
            return 0.0;
        };
        let names = frame
            .query_selector(".tl-corner")
            .ok()
            .flatten()
            .map_or(0.0, |names| names.get_bounding_client_rect().width());
        let left = frame.get_bounding_client_rect().left() + names;
        drag.pressed_at - left - day_starts
    }

    fn released(self, ev: &ev::PointerEvent) {
        let pointer = ev.pointer_id();
        if self
            .drag
            .with_value(|drag| drag.as_ref().is_some_and(|drag| drag.pointer == pointer))
        {
            self.end(true);
        } else {
            self.forget_press();
        }
    }

    /// Ends the drag: saves the days the bar is on, or puts it back
    /// (Escape, a pointer cancelled).
    fn end(self, save: bool) {
        self.forget_press();
        let Some(drag) = self.drag.try_update_value(Option::take).flatten() else {
            return;
        };
        let draft = self.draft.try_get_untracked().flatten();
        if let (true, Some(draft)) = (save, draft)
            && (drag.grip == Grip::Draw || (draft.start, draft.end) != drag.from)
        {
            self.store.send(Msg::BarDropped {
                issue: draft.issue,
                start: draft.start,
                due: draft.end,
            });
        }
        self.draft.try_set(None);
    }

    /// A click on the track of a row: on its bar, unless it ends a drag, it
    /// opens the issue.
    fn clicked(self, ev: &ev::MouseEvent, issue: IssueId) {
        let on_bar = self.on_bar.get_value() || grip_at(ev.target()).is_some();
        self.on_bar.set_value(false);
        if self.swallow_click.get_value() {
            self.swallow_click.set_value(false);
        } else if on_bar {
            self.store.send(Msg::IssueOpened(issue));
        }
    }

    /// A key on a bar: the arrows move it a day, with Shift its end; Enter
    /// saves where it is, and Escape puts it back.
    fn key(self, ev: &ev::KeyboardEvent, issue: &IssueId, bar: (Day, Day)) {
        let draft = self.draft.with_untracked(|draft| {
            draft
                .as_ref()
                .filter(|draft| draft.issue == *issue)
                .map(|draft| (draft.start, draft.end))
        });
        let by = match ev.key().as_str() {
            "ArrowLeft" => -1,
            "ArrowRight" => 1,
            "Enter" | " " => {
                ev.prevent_default();
                if let Some((start, due)) = draft {
                    self.store.send(Msg::BarDropped {
                        issue: issue.clone(),
                        start,
                        due,
                    });
                    self.draft.set(None);
                } else {
                    self.store.send(Msg::IssueOpened(issue.clone()));
                }
                return;
            }
            _ => return,
        };
        if ev.ctrl_key() || ev.alt_key() || ev.meta_key() || self.is_busy() || !self.may_move() {
            return;
        }
        ev.prevent_default();
        let grip = if ev.shift_key() {
            Grip::End
        } else {
            Grip::Whole
        };
        let (start, end) = stretched(draft.unwrap_or(bar), grip, by);
        self.draft.set(Some(Draft {
            issue: issue.clone(),
            start,
            end,
        }));
    }
}

/// The part of a bar an event is on.
fn grip_at(target: Option<web_sys::EventTarget>) -> Option<Grip> {
    let element = target?.dyn_into::<web_sys::Element>().ok()?;
    let part = element.closest("[data-grip]").ok().flatten()?;
    match part.get_attribute("data-grip")?.as_str() {
        "start" => Some(Grip::Start),
        "end" => Some(Grip::End),
        _ => Some(Grip::Whole),
    }
}

/// How many whole days there are in `pixels`.
fn whole_days(pixels: f64, day: f64) -> i32 {
    // Within the calendar, a few thousand days at most.
    #[allow(clippy::cast_possible_truncation)]
    let days = (pixels / day).floor() as i32;
    days
}

/// What the last bar moved answered (D77).
fn dates_notice() -> Option<impl IntoView> {
    store()
        .project(|page| page.timeline().notice().cloned())
        .map(|notice| match notice {
            TimelineNotice::ChangedMeanwhile => card_box(move || tt().changed_meanwhile),
            TimelineNotice::Unsure => card_box(move || tt().unsure),
            TimelineNotice::NotAllowed => card_box(move || tt().not_allowed),
            TimelineNotice::IssueGone => card_box(move || tt().issue_gone),
            TimelineNotice::Failed(failure) => view! {
                <div class="card-notice">
                    <FailureNotice failure=failure/>
                </div>
            }
            .into_any(),
        })
}

#[component]
pub fn TimelineTab() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Loading,
        Failed,
        Loaded,
    }
    // The workflow says what is done, and the sprints give dates (D77).
    let state = Memo::new(move |_| {
        store.project(|page| match page.board().workflow() {
            Loadable::Failed => Some(State::Failed),
            Loadable::Loaded(_) if page.timeline_rows().is_some() => Some(State::Loaded),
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
                    <NoticeBox notice=move || tt().sprints_failed dot="dot signal"/>
                    <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetrySprintsPressed)>
                        {move || bt().try_again}
                    </button>
                </div>
            })}
        }
    };
    let body = move || {
        match state.get() {
        Some(State::Loaded) => view! { <Plan/> }.into_any(),
        Some(State::Failed) => view! {
            <div class="failed">
                <NoticeBox notice=move || bt().failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>{move || t().retry}</button>
            </div>
        }
        .into_any(),
        // Still reading, unless a read failed: its notice offers to retry.
        _ => (!issues_failed.get() && !sprints_failed.get())
            .then(|| view! { <p class="loading" aria-busy="true">{move || tt().loading}</p> })
            .into_any(),
    }
    };
    view! {
        <div class="status" role="status">{board_notice}{dates_notice}{read_failures}</div>
        {body}
        {move || panel.get().then(|| view! { <IssuePanelDialog/> })}
    }
}

/// The rows of the timeline, in order, each found by its issue: a row
/// stays on the page while its issue changes, and keeps the focus.
#[derive(Debug, Clone, PartialEq, Default)]
struct Rows {
    order: Vec<IssueId>,
    by_issue: HashMap<IssueId, TimelineRow>,
}

#[component]
fn Plan() -> impl IntoView {
    let store = store();
    let today = time::today();
    let rows = Memo::new(move |_| {
        store.project(|page| {
            let rows = page.timeline_rows().unwrap_or_default();
            Rows {
                order: rows.iter().map(|row| row.issue.id.clone()).collect(),
                by_issue: rows
                    .into_iter()
                    .map(|row| (row.issue.id.clone(), row))
                    .collect(),
            }
        })
    });
    let zoom = Memo::new(move |_| store.project(|page| page.timeline().zoom()));
    let calendar = Memo::new(move |_| {
        let (first, last) =
            store.project(|page| page.timeline_days(today).unwrap_or((today, today)));
        Calendar::of(first, last, zoom.get())
    });
    let frame = NodeRef::<leptos::html::Div>::new();
    let bars = Bars {
        store,
        calendar,
        frame,
        draft: RwSignal::new(None),
        drag: StoredValue::new(None),
        press: StoredValue::new(None),
        hold: StoredValue::new(None),
        swallow_click: StoredValue::new(false),
        on_bar: StoredValue::new(false),
    };
    // Escape puts a bar back, wherever the focus is; the panel is not open
    // meanwhile.
    let escape = window_event_listener(ev::keydown, move |ev: ev::KeyboardEvent| {
        if ev.key() == "Escape" && (bars.is_busy() || bars.draft.with_untracked(Option::is_some)) {
            ev.prevent_default();
            bars.end(false);
            bars.draft.set(None);
        }
    });
    on_cleanup(move || {
        escape.remove();
        bars.end(false);
    });

    // The day at the left of what is seen, kept there when the calendar
    // changes: another zoom, or a bar taken further away.
    let left_day = StoredValue::new(None::<f64>);
    let show = move |day: f64| {
        request_animation_frame(move || {
            let (Some(frame), Some(calendar)) =
                (frame.get_untracked(), calendar.try_get_untracked())
            else {
                return;
            };
            #[allow(clippy::cast_possible_truncation)]
            frame.set_scroll_left((day * day_width(calendar.zoom)).round() as i32);
        });
    };
    // Today, with a little of what came before.
    let show_today = move || {
        let calendar = calendar.get_untracked();
        let before = 160.0 / day_width(calendar.zoom);
        show((f64::from(today.since(calendar.start)) - before).max(0.0));
    };
    Effect::new(move |last: Option<Calendar>| {
        let calendar = calendar.get();
        match (last, left_day.get_value()) {
            (Some(last), Some(day)) if last != calendar => {
                show(day + f64::from(last.start.since(calendar.start)));
            }
            (Some(_), _) => {}
            (None, _) => show_today(),
        }
        calendar
    });
    let on_scroll = move |_| {
        let day = day_width(calendar.get_untracked().zoom);
        left_day.set_value(Some(bars.scrolled() / day));
    };

    let hides_done = Memo::new(move |_| store.project(|page| page.timeline().hides_done()));
    let writes = Memo::new(move |_| store.project(|page| page.writes()));
    let zoom_button = move |which: Zoom, label: fn(&TimelineTexts) -> &'static str| {
        view! {
            <button type="button" class="filter"
                aria-pressed=move || (zoom.get() == which).to_string()
                on:click=move |_| store.send(Msg::TimelineZoomChosen(which))>
                {move || label(tt())}
            </button>
        }
    };
    let sprints = Memo::new(move |_| {
        store.project(|page| {
            page.timeline_sprints()
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let empty = move || rows.with(|rows| rows.order.is_empty());
    // What a bar being moved takes, said as it changes.
    let said = move || {
        bars.draft
            .get()
            .map(|draft| days_text(draft.start, draft.end, store.with(|app| app.language())))
    };
    view! {
        <div class="tl-tools">
            <div class="board-scope" role="group" aria-label=move || tt().zoom_label>
                {zoom_button(Zoom::Weeks, |t| t.weeks)}
                {zoom_button(Zoom::Months, |t| t.months)}
                {zoom_button(Zoom::Quarters, |t| t.quarters)}
            </div>
            <div class="board-scope">
                <button type="button" class="filter" aria-pressed=move || hides_done.get().to_string()
                    on:click=move |_| store.send(Msg::TimelineDoneToggled)>
                    {move || tt().hide_done}
                </button>
                <button type="button" class="filter" on:click=move |_| show_today()>
                    {move || tt().today}
                </button>
            </div>
            {move || writes.get().then(|| view! { <p class="tl-hint">{move || tt().hint}</p> })}
        </div>
        <p class="sr-only" id="timeline-help">{move || if writes.get() { tt().bar_help } else { "" }}</p>
        <p class="sr-only" aria-live="polite">{said}</p>
        <div class="tl" node_ref=frame role="region" tabindex="0"
            aria-label=move || tt().label
            class:dragging=move || bars.draft.with(Option::is_some)
            on:scroll=on_scroll>
            <div class="tl-canvas"
                style:--tl-days=move || px(calendar.get().width())
                style:--tl-week=move || px(day_width(zoom.get()) * 7.0)>
                <Scale calendar=calendar today=today/>
                <Sprints calendar=calendar sprints=sprints/>
                <Lines calendar=calendar today=today/>
                <div class="tl-body">
                <Links rows=rows bars=bars/>
                <ul class="tl-rows">
                    <For
                        each=move || rows.with(|rows| rows.order.clone())
                        key=IssueId::clone
                        children=move |id| view! { <Row id=id rows=rows bars=bars today=today/> }
                    />
                </ul>
                </div>
                {move || empty().then(|| view! {
                    <p class="tl-empty">{move || if hides_done.get() { tt().all_done } else { tt().empty }}</p>
                })}
            </div>
        </div>
    }
}

// Positions are set property by property (`style:left`): the page's
// Content-Security-Policy refuses `style` attributes (D61).
fn px(length: f64) -> String {
    format!("{length}px")
}

/// «1 dic 2026 – 10 dic 2026», or a single day.
fn days_text(start: Day, end: Day, language: ceiba_ui::Language) -> String {
    let first = time::civil(&start.iso(), language);
    if start == end {
        return first;
    }
    format!("{first} – {}", time::civil(&end.iso(), language))
}

fn stretch_label(unit: Unit, start: Day, language: ceiba_ui::Language) -> String {
    let (year, month, day) = start.date();
    match unit {
        Unit::Week => day.to_string(),
        Unit::Month => time::month(&start.iso(), language, false),
        Unit::Quarter => around(tt().quarter, &((month - 1) / 3 + 1).to_string()),
        Unit::Year => year.to_string(),
    }
}

/// The two lines of the scale: the months over the weeks, or the years
/// over the months or the quarters.
#[component]
fn Scale(calendar: Memo<Calendar>, today: Day) -> impl IntoView {
    let store = store();
    let line = move |large: bool| {
        let calendar = calendar.get();
        let language = store.with(|app| app.language());
        let (top, low) = units(calendar.zoom);
        let unit = if large { top } else { low };
        stretches(calendar, unit)
            .into_iter()
            .map(|(start, left, width)| {
                let label = if large && unit == Unit::Month {
                    time::month(&start.iso(), language, true)
                } else {
                    stretch_label(unit, start, language)
                };
                view! { <span class="tl-tick" style:left=px(left) style:width=px(width)><b>{label}</b></span> }
            })
            .collect_view()
    };
    let today_at = move || calendar.get().place(today, today).map(|(left, _)| left);
    view! {
        // The dates of a bar are said with it.
        <div class="tl-scale" aria-hidden="true">
            <div class="tl-corner"></div>
            <div class="tl-ticks">
                <div class="tl-line large">{move || line(true)}</div>
                <div class="tl-line">{move || line(false)}</div>
                {move || today_at().map(|left| view! {
                    <span class="tl-today-tag" style:left=px(left)>{move || tt().today}</span>
                })}
            </div>
        </div>
    }
}

/// The lines between the small units of the scale and the one of today,
/// behind the bars.
#[component]
fn Lines(calendar: Memo<Calendar>, today: Day) -> impl IntoView {
    let lines = move || {
        let calendar = calendar.get();
        stretches(calendar, units(calendar.zoom).1)
            .into_iter()
            .map(|(_, left, _)| view! { <i style:left=px(left)></i> })
            .collect_view()
    };
    let today_at = move || {
        let calendar = calendar.get();
        calendar
            .place(today, today)
            .map(|(left, width)| left + width / 2.0)
    };
    view! {
        <div class="tl-lines" aria-hidden="true"
            class:weekends=move || calendar.get().zoom == Zoom::Weeks>
            {lines}
            {move || today_at().map(|left| view! { <i class="now" style:left=px(left)></i> })}
        </div>
    }
}

/// The sprints with dates, above the rows.
#[component]
fn Sprints(calendar: Memo<Calendar>, sprints: Memo<Vec<Sprint>>) -> impl IntoView {
    let store = store();
    let dated = Memo::new(move |_| {
        sprints.with(|sprints| {
            sprints
                .iter()
                .filter_map(|sprint| sprint_days(sprint).map(|days| (sprint.clone(), days)))
                .collect::<Vec<_>>()
        })
    });
    move || {
        (!dated.with(Vec::is_empty)).then(|| {
            let calendar = calendar.get();
            let language = store.with(|app| app.language());
            let bands = dated
                .get()
                .into_iter()
                .filter_map(|(sprint, (start, end))| {
                    let (left, width) = calendar.place(start, end)?;
                    let days = days_text(start, end, language);
                    let title = format!("{} · {days}", sprint.name);
                    let active = sprint.state == SprintState::Active;
                    Some(view! {
                        <li class="tl-sprint" class:active=active style:left=px(left) style:width=px(width) title=title>
                            <span>{sprint.name}</span>
                            <span class="sr-only">{days}</span>
                        </li>
                    })
                })
                .collect_view();
            view! {
                <div class="tl-sprints">
                    <div class="tl-side">{move || tt().sprints}</div>
                    <ul class="tl-bands" aria-label=move || tt().sprints>{bands}</ul>
                </div>
            }
        })
    }
}

/// How far an arrow goes from a bar before it turns, in pixels.
const TURN: f64 = 9.0;

/// The way from the end of a bar to the start of another: along `x` in
/// pixels, and along the rows in halves of one, so that it holds whatever
/// the height of a row is. Beside the end of the first, down or up to the
/// other; or, when that one starts before, back between two rows.
fn arrow(from: (f64, usize), to: (f64, usize)) -> String {
    let half = |row: usize| f64::from(u32::try_from(row).unwrap_or(u32::MAX)) * 2.0 + 1.0;
    let (from_x, to_x) = (from.0, to.0);
    let (from_y, to_y) = (half(from.1), half(to.1));
    let out = from_x + TURN;
    if to_x - TURN >= out {
        return format!("M{from_x} {from_y}H{out}V{to_y}H{to_x}");
    }
    let between = if to_y > from_y {
        from_y + 1.0
    } else {
        from_y - 1.0
    };
    let back = to_x - TURN;
    format!("M{from_x} {from_y}H{out}V{between}H{back}V{to_y}H{to_x}")
}

/// The arrows from what must be done before to what waits for it (E4-9,
/// D78), over the rows. They follow a bar being moved. Each bar says the
/// same in words.
#[component]
fn Links(rows: Memo<Rows>, bars: Bars) -> impl IntoView {
    let store = store();
    let links = Memo::new(move |_| store.project(|page| page.timeline_links().unwrap_or_default()));
    // The row of an issue, and where its bar starts and ends.
    let at = move |id: &IssueId| -> Option<(usize, f64, f64)> {
        let (row, saved) = rows.with(|rows| {
            let row = rows.order.iter().position(|known| known == id)?;
            Some((row, rows.by_issue.get(id)?.bar?))
        })?;
        let (start, end) = bars.draft_of(id).unwrap_or((saved.start, saved.end));
        let (left, width) = bars.calendar.get().place(start, end)?;
        Some((row, left, left + width))
    };
    let drawn = move |link: TimelineLink| {
        let (from_row, _, from_end) = at(&link.blocker)?;
        let (to_row, to_start, _) = at(&link.blocked)?;
        let way = arrow((from_end, from_row), (to_start, to_row));
        // The head, in the same units: half a row is about twenty pixels.
        let y = f64::from(u32::try_from(to_row).ok()?) * 2.0 + 1.0;
        let head = format!(
            "{to_start},{y} {back},{} {back},{}",
            y - 0.22,
            y + 0.22,
            back = to_start - 7.0
        );
        Some(view! {
            <g class:clash=link.clashes>
                <path d=way/>
                <polygon points=head/>
            </g>
        })
    };
    move || {
        (!links.with(Vec::is_empty)).then(|| {
            let count = move || rows.with(|rows| rows.order.len());
            let width = move || bars.calendar.get().width();
            view! {
                <svg class="tl-links" aria-hidden="true" preserveAspectRatio="none"
                    viewBox=move || format!("0 0 {} {}", width(), count() * 2)
                    style:--tl-count=move || count().to_string()>
                    {move || links.get().into_iter().filter_map(drawn).collect_view()}
                </svg>
            }
        })
    }
}

/// How full a bar is drawn: an epic, what its children have done; any other
/// issue, how far its status has come, as its mark (empty, half, full).
fn filled(group: Option<StatusGroup>, epic: Option<Progress>) -> usize {
    match (group, epic) {
        (Some(StatusGroup::Done), _) => 100,
        (_, Some(progress)) if progress.total > 0 => progress.done * 100 / progress.total,
        (Some(StatusGroup::InProgress), _) => 50,
        _ => 0,
    }
}

#[component]
fn Row(id: IssueId, rows: Memo<Rows>, bars: Bars, today: Day) -> impl IntoView {
    let store = store();
    let row = {
        let id = id.clone();
        Memo::new(move |_| rows.with(|rows| rows.by_issue.get(&id).cloned()))
    };
    // The row goes as soon as its issue does; until then, its last values.
    let of = move |read: fn(&TimelineRow) -> String| {
        row.with(|row| row.as_ref().map(read).unwrap_or_default())
    };
    let level = Memo::new(move |_| row.with(|row| row.as_ref().map_or(0, |row| row.level)));
    let epic = Memo::new(move |_| {
        row.with(|row| {
            row.as_ref()
                .is_some_and(|row| row.issue.issue_type == ceiba_ui::gateway::IssueType::Epic)
        })
    });
    let open = Memo::new(move |_| row.with(|row| row.as_ref().is_some_and(|row| row.open)));
    let progress = Memo::new(move |_| row.with(|row| row.as_ref().and_then(|row| row.progress)));
    let parent = Memo::new(move |_| progress.with(Option::is_some));
    let kind = move || {
        row.with(|row| {
            row.as_ref()
                .map_or("", |row| type_name(row.issue.issue_type))
        })
    };
    let toggle = {
        let id = id.clone();
        move || {
            let id = id.clone();
            parent.get().then(|| {
                view! {
                    <button type="button" class="tl-toggle"
                        aria-expanded=move || open.get().to_string()
                        aria-label=move || around(tt().children_of, &of(|row| row.issue.key.clone()))
                        on:click=move |_| store.send(Msg::TimelineRowToggled(id.clone()))>
                        {menu_icon("M6 3l5 5-5 5")}
                    </button>
                }
            })
        }
    };
    let progress_text = move || {
        progress.get().map(|progress| {
            let short = format!("{}/{}", progress.done, progress.total);
            let said = format!(
                "{}{}{}{}{}",
                tt().progress.0,
                progress.done,
                tt().progress.1,
                progress.total,
                tt().progress.2
            );
            view! {
                <span class="tl-progress" title=said.clone()>
                    <span aria-hidden="true">{short}</span>
                    <span class="sr-only">{said.clone()}</span>
                </span>
            }
        })
    };

    // The bar: where it is being taken, or where it is.
    let saved = Memo::new(move |_| row.with(|row| row.as_ref().and_then(|row| row.bar)));
    let days = {
        let id = id.clone();
        Memo::new(move |_| {
            bars.draft_of(&id)
                .or_else(|| saved.get().map(|bar| (bar.start, bar.end)))
        })
    };
    let drafted = {
        let id = id.clone();
        Memo::new(move |_| bars.draft_of(&id).is_some())
    };
    let waiting = {
        let id = id.clone();
        Memo::new(move |_| store.project(|page| page.timeline().saving() == Some(&id)))
    };
    let has_bar = Memo::new(move |_| days.with(Option::is_some));
    let movable = Memo::new(move |_| store.project(|page| page.can_move_bars()));
    let done = move || {
        row.with(|row| {
            row.as_ref()
                .is_some_and(|row| row.group == Some(StatusGroup::Done))
        })
    };
    let late = Memo::new(move |_| {
        !done()
            && saved
                .get()
                .is_some_and(|bar| bar.source == BarSource::Own && bar.end < today)
    });
    let fill = move || {
        row.with(|row| {
            row.as_ref().map_or(0, |row| {
                filled(row.group, row.progress.filter(|_| epic.get()))
            })
        })
    };
    let source = move || match (drafted.get(), saved.get().map(|bar| bar.source)) {
        (false, Some(BarSource::Sprint)) => Some(tt().from_sprint),
        (false, Some(BarSource::Children)) => Some(tt().from_children),
        _ => None,
    };
    // Not while the bar is being taken elsewhere.
    let too_soon = move || {
        let keys = row.with(|row| {
            let row = row.as_ref().filter(|_| !drafted.get())?;
            (!row.too_soon.is_empty()).then(|| row.too_soon.join(", "))
        })?;
        Some(around(tt().too_soon, &keys))
    };
    let bar_label = move || {
        let language = store.with(|app| app.language());
        let mut label = format!(
            "{} · {}",
            of(|row| row.issue.key.clone()),
            of(|row| row.issue.title.clone())
        );
        if let Some((start, end)) = days.get() {
            label.push_str(", ");
            label.push_str(&days_text(start, end, language));
        }
        if let Some(source) = source() {
            label.push_str(", ");
            label.push_str(source);
        }
        if late.get() {
            label.push_str(", ");
            label.push_str(tt().late);
        }
        if let Some(too_soon) = too_soon() {
            label.push_str(", ");
            label.push_str(&too_soon);
        }
        label
    };
    let place = Memo::new(move |_| {
        days.get()
            .and_then(|(start, end)| bars.calendar.get().place(start, end))
    });
    let bar = {
        let id = id.clone();
        move || {
            let (typed, left) = (id.clone(), id.clone());
            (has_bar.get() && place.with(Option::is_some)).then(|| {
                view! {
                    <div class="tl-bar" role="button" tabindex="0" data-grip="whole"
                        class:epic=move || epic.get()
                        class:inferred=move || source().is_some()
                        class:movable=move || movable.get()
                        class:drafted=move || drafted.get()
                        class:waiting=move || waiting.get()
                        // Too short to hold its two ends.
                        class:short=move || place.get().is_some_and(|(_, width)| width < 28.0)
                        style:left=move || px(place.get().map_or(0.0, |(left, _)| left))
                        style:width=move || px(place.get().map_or(0.0, |(_, width)| width))
                        title=bar_label
                        aria-label=bar_label
                        aria-describedby="timeline-help"
                        aria-busy=move || waiting.get().to_string()
                        on:keydown=move |ev: ev::KeyboardEvent| {
                            if let Some(bar) = saved.get_untracked() {
                                bars.key(&ev, &typed, (bar.start, bar.end));
                            }
                        }
                        // Days moved with the keyboard and not saved go back.
                        on:blur=move |_| {
                            if !bars.holds(&left) && drafted.get_untracked() {
                                bars.draft.set(None);
                            }
                        }>
                        <span class="tl-fill" style:width=move || format!("{}%", fill())></span>
                        {move || movable.get().then(|| view! {
                            <span class="tl-grip start" data-grip="start"></span>
                            <span class="tl-grip end" data-grip="end"></span>
                        })}
                    </div>
                }
            })
        }
    };
    // Beside the bar: the days while they change, or that it is late.
    let beside = move || {
        let (left, width) = place.get()?;
        let text = if drafted.get() {
            let (start, end) = days.get()?;
            days_text(start, end, store.with(|app| app.language()))
        } else if let Some(too_soon) = too_soon() {
            too_soon
        } else if late.get() {
            tt().late.to_owned()
        } else {
            return None;
        };
        let class = if drafted.get() {
            "tl-beside days"
        } else {
            "tl-beside"
        };
        Some(view! {
            <span class=class aria-hidden="true" style:left=px(left + width + TURN + 5.0)>{text}</span>
        })
    };
    // A row that leaves the view while it is pressed or dragged puts the
    // drag away.
    {
        let id = id.clone();
        on_cleanup(move || {
            if bars.holds(&id) {
                bars.end(false);
            }
        });
    }
    let (opened, pressed, clicked) = (id.clone(), id.clone(), id.clone());
    view! {
        <li class="tl-row" data-issue=id.0.clone() data-level=move || level.get().to_string()
            class:epic=move || epic.get()>
            <div class="tl-side">
                {toggle}
                <button type="button" class="tl-name"
                    title=move || format!("{} · {}", kind(), of(|row| row.issue.title.clone()))
                    on:click=move |_| store.send(Msg::IssueOpened(opened.clone()))>
                    <span class="key">{move || of(|row| row.issue.key.clone())}</span>
                    <span class="tl-title">{move || of(|row| row.issue.title.clone())}</span>
                </button>
                {progress_text}
            </div>
            <div class="tl-track"
                class:drawable=move || movable.get() && !has_bar.get()
                on:click=move |ev: ev::MouseEvent| bars.clicked(&ev, clicked.clone())
                on:pointerdown=move |ev: ev::PointerEvent| {
                    let bar = saved.get_untracked().map(|bar| (bar.start, bar.end));
                    bars.pressed(&ev, pressed.clone(), bar);
                }
                on:pointermove=move |ev: ev::PointerEvent| bars.moved(&ev)
                on:pointerup=move |ev: ev::PointerEvent| bars.released(&ev)
                on:pointercancel=move |_| bars.end(false)
                on:lostpointercapture=move |_| bars.end(false)
                // A finger that lifted a bar drags it; the timeline stays.
                on:touchmove=move |ev| {
                    if bars.drag.with_value(Option::is_some) {
                        ev.prevent_default();
                    }
                }
                // Holding a finger on a bar opens no menu of the browser.
                on:contextmenu=move |ev| {
                    if bars.is_busy() {
                        ev.prevent_default();
                    }
                }>
                {bar}
                {beside}
            </div>
        </li>
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    #[test]
    fn the_calendar_starts_a_week_or_a_month_with_room_around() {
        let (first, last) = (day("2026-12-10"), day("2027-06-20"));
        let weeks = Calendar::of(first, last, Zoom::Weeks);
        assert_eq!(weeks.start, day("2026-11-23"));
        assert!(weeks.start.plus(weeks.days) > last);
        let months = Calendar::of(first, last, Zoom::Months);
        assert_eq!(months.start, day("2026-11-01"));
        // A short project still fills the window.
        let short = Calendar::of(first, first, Zoom::Quarters);
        assert!(short.width() >= AT_LEAST);
    }

    #[test]
    fn bars_are_placed_with_both_days_and_cut_at_the_edges() {
        let calendar = Calendar {
            start: day("2026-12-01"),
            days: 10,
            zoom: Zoom::Months,
        };
        assert_eq!(
            calendar.place(day("2026-12-02"), day("2026-12-03")),
            Some((8.0, 16.0))
        );
        assert_eq!(
            calendar.place(day("2026-11-01"), day("2026-12-01")),
            Some((0.0, 8.0))
        );
        assert_eq!(
            calendar.place(day("2026-12-10"), day("2027-12-01")),
            Some((72.0, 8.0))
        );
        assert_eq!(calendar.place(day("2026-12-11"), day("2026-12-12")), None);
        assert_eq!(calendar.place(day("2026-11-11"), day("2026-11-12")), None);
    }

    #[test]
    fn the_scale_covers_the_calendar_without_gaps() {
        for zoom in [Zoom::Weeks, Zoom::Months, Zoom::Quarters] {
            let calendar = Calendar::of(day("2024-02-20"), day("2027-03-05"), zoom);
            let (large, small) = units(zoom);
            for unit in [large, small] {
                let mut at = 0.0;
                for (_, left, width) in stretches(calendar, unit) {
                    assert_eq!(left, at);
                    at = left + width;
                }
                assert_eq!(at, calendar.width());
            }
        }
    }

    #[test]
    fn a_bar_moves_whole_or_by_its_ends() {
        let from = (day("2026-12-10"), day("2026-12-12"));
        let moved = |grip, by| {
            let (start, end) = stretched(from, grip, by);
            (start.iso(), end.iso())
        };
        let days = |start: &str, end: &str| (start.to_owned(), end.to_owned());
        assert_eq!(moved(Grip::Whole, -3), days("2026-12-07", "2026-12-09"));
        assert_eq!(moved(Grip::Start, 1), days("2026-12-11", "2026-12-12"));
        // An end never passes the other.
        assert_eq!(moved(Grip::Start, 9), days("2026-12-12", "2026-12-12"));
        assert_eq!(moved(Grip::End, -9), days("2026-12-10", "2026-12-10"));
        assert_eq!(moved(Grip::Draw, -2), days("2026-12-08", "2026-12-10"));
        assert_eq!(moved(Grip::Draw, 2), days("2026-12-10", "2026-12-12"));
    }

    #[test]
    fn an_arrow_goes_ahead_or_back_between_the_rows() {
        // To the row below, with room: beside the first bar and ahead.
        assert_eq!(arrow((100.0, 0), (140.0, 1)), "M100 1H109V3H140");
        // Upwards.
        assert_eq!(arrow((100.0, 2), (140.0, 0)), "M100 5H109V1H140");
        // Without room, it turns back between the rows.
        assert_eq!(arrow((100.0, 0), (60.0, 2)), "M100 1H109V2H51V5H60");
        assert_eq!(arrow((100.0, 2), (60.0, 1)), "M100 5H109V4H51V3H60");
    }

    #[test]
    fn a_bar_is_as_full_as_its_work() {
        let half = Some(Progress { done: 1, total: 4 });
        assert_eq!(filled(Some(StatusGroup::ToDo), None), 0);
        assert_eq!(filled(Some(StatusGroup::InProgress), None), 50);
        assert_eq!(filled(Some(StatusGroup::Done), None), 100);
        assert_eq!(filled(Some(StatusGroup::InProgress), half), 25);
        assert_eq!(filled(Some(StatusGroup::Done), half), 100);
    }
}
