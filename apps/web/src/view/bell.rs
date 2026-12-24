//! The bell with the notifications of the person (E9-2, D72): only with its
//! plugin.

use ceiba_ui::Msg;
use ceiba_ui::gateway::{Notification, NotificationReason};
use leptos::ev;
use leptos::prelude::*;

use super::{focus, focus_first_item, menu_keys, store};
use crate::time;

const MENU: &str = ".menu.bell-menu";

#[component]
pub fn BellButton() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().bell;
    let open = RwSignal::new(false);
    let on = Memo::new(move |_| store.with(|app| app.bell().notifications().is_some()));
    let unread = Memo::new(move |_| store.with(|app| app.bell().unread()));
    let notifications = Memo::new(move |_| {
        store.with(|app| app.bell().notifications().unwrap_or_default().to_vec())
    });
    let name = move || match unread.get() {
        0 => t().title.to_owned(),
        unread => format!("{}: {unread} {}", t().title, t().unread),
    };
    let escape = window_event_listener(ev::keydown, move |ev: ev::KeyboardEvent| {
        if ev.key() == "Escape" && open.get_untracked() {
            open.set(false);
            focus(".bell");
        }
    });
    // Seen while the event goes down, so that opening the menu of the
    // person, which stops its click, closes this one too.
    let outside = window_event_listener_untyped("pointerdown", move |ev| {
        let inside = ev.target().is_some_and(|target| {
            use wasm_bindgen::JsCast;
            target
                .dyn_ref::<web_sys::Element>()
                .and_then(|element| element.closest(".bell-wrap").ok().flatten())
                .is_some()
        });
        if !inside {
            open.set(false);
        }
    });
    on_cleanup(move || {
        escape.remove();
        outside.remove();
    });
    let press = move |id: String| {
        open.set(false);
        store.send(Msg::NotificationPressed(id));
    };
    move || {
        on.get().then(|| view! {
            <div class="bell-wrap">
                <button
                    class="bell"
                    type="button"
                    aria-haspopup="menu"
                    aria-label=name
                    title=move || t().title
                    aria-expanded=move || open.get().to_string()
                    on:click=move |_| {
                        open.update(|open| *open = !*open);
                        if open.get_untracked() {
                            store.send(Msg::BellOpened);
                            focus_first_item(MENU);
                        }
                    }
                >
                    <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><path d="M10 2.8a4.7 4.7 0 0 0-4.7 4.7c0 4.2-1.8 5.6-1.8 6.5h13c0-.9-1.8-2.3-1.8-6.5A4.7 4.7 0 0 0 10 2.8ZM8.2 16.5a1.9 1.9 0 0 0 3.6 0"/></svg>
                    {move || (unread.get() > 0).then(|| view! {
                        <span class="count" aria-hidden="true">
                            {if unread.get() > 9 { "9+".to_owned() } else { unread.get().to_string() }}
                        </span>
                    })}
                </button>
                {move || open.get().then(|| view! {
                    <div class="menu bell-menu" role="menu" aria-label=move || t().title
                        on:keydown=move |ev: ev::KeyboardEvent| menu_keys(&ev, MENU)>
                        <div class="menu-head">
                            <b>{move || t().title}</b>
                            {move || (unread.get() > 0).then(|| view! {
                                <button role="menuitem" type="button"
                                    on:click=move |_| {
                                        store.send(Msg::MarkAllReadPressed);
                                        // This button goes; the focus stays in the menu.
                                        focus_first_item(MENU);
                                    }>
                                    {move || t().all_read}
                                </button>
                            })}
                        </div>
                        {move || notifications.get().is_empty().then(|| view! {
                            <p class="help">{move || t().empty}</p>
                        })}
                        <For
                            each=move || notifications.get()
                            key=|shown| (shown.id.clone(), shown.read)
                            children=move |shown| view! { <Item shown press/> }
                        />
                    </div>
                })}
            </div>
        })
    }
}

#[component]
fn Item(shown: Notification, press: impl Fn(String) + Copy + 'static) -> impl IntoView {
    let store = store();
    let reason = shown.reason.clone();
    let did = move || {
        let text = &store.texts().bell;
        match &reason {
            NotificationReason::Assigned => text.assigned.to_owned(),
            NotificationReason::Mentioned => text.mentioned.to_owned(),
            NotificationReason::Commented => text.commented.to_owned(),
            NotificationReason::Attached => text.attached.to_owned(),
            NotificationReason::StatusChanged(status) => {
                let (before, after) = text.status_changed;
                format!("{before}{status}{after}")
            }
        }
    };
    let when = shown.occurred_at.clone();
    let when = move || time::local(&when, store.with(|app| app.language()), true);
    let id = shown.id.clone();
    view! {
        <button role="menuitem" type="button" class="notice-item" class:unread=!shown.read
            on:click=move |_| press(id.clone())>
            <span class="what"><b>{shown.actor}</b> " " {did}</span>
            <span class="issue">{shown.issue_key} " · " {shown.issue_title}</span>
            <span class="when">
                {move || when()}
                {(!shown.read).then(|| view! {
                    <span class="sr-only">" · " {move || store.texts().bell.unread}</span>
                })}
            </span>
        </button>
    }
}
