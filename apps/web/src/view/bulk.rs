//! Changing and deleting many issues of the list at once (E8-4): the
//! checkboxes, the bar of the selection, its two dialogs and what the last
//! one answered.

use std::collections::HashSet;

use ceiba_ui::Msg;
use ceiba_ui::gateway::{AccountId, IssueId, Priority, StatusId};
use ceiba_ui::screens::bulk::{BulkDialog, BulkError, BulkSaid, DrawnSelection, Refusal, Refused};
use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::board::{around, bt, edit_error_text, priority_text};
use super::dialogs::{CloseButton, Modal};
use super::{FailureNotice, NoticeBox, Spinner, focus, store};
use crate::texts::BulkTexts;

/// The values of a selector that are not an identifier.
const KEEP: &str = "";
const EMPTY: &str = "none";

fn text() -> &'static BulkTexts {
    &store().texts().list.bulk
}

/// The checkbox the event came from.
fn checkbox(ev: &ev::Event) -> Option<web_sys::HtmlInputElement> {
    ev.target()?.dyn_into().ok()
}

/// The checkbox of the header: the rows drawn, or none.
#[component]
pub fn SelectDrawn(ids: Memo<Vec<IssueId>>, selected: Memo<HashSet<IssueId>>) -> impl IntoView {
    let store = store();
    let drawn = Memo::new(move |_| {
        ids.with(|ids| selected.with(|selected| DrawnSelection::of(ids, selected)))
    });
    view! {
        <label class="list-check">
            <input type="checkbox" aria-label=move || text().select_drawn
                prop:checked=move || drawn.get() == DrawnSelection::All
                prop:indeterminate=move || drawn.get() == DrawnSelection::Some
                on:change=move |ev| {
                    store.send(Msg::DrawnSelectionToggled);
                    // The browser has already ticked it: it shows what is so,
                    // also when nothing changed.
                    if let Some(input) = checkbox(&ev) {
                        let now = store.peek_project(|page| Some(page.drawn_selection()));
                        input.set_checked(now == Some(DrawnSelection::All));
                        input.set_indeterminate(now == Some(DrawnSelection::Some));
                    }
                }/>
        </label>
    }
}

#[component]
pub fn SelectRow(
    id: IssueId,
    /// The key and the title, for its name.
    named: Signal<String>,
    selected: Memo<HashSet<IssueId>>,
) -> impl IntoView {
    let store = store();
    let shown = id.clone();
    view! {
        <label class="list-check">
            <input type="checkbox"
                aria-label=move || around(text().select_row, &named.get())
                prop:checked=move || selected.with(|selected| selected.contains(&shown))
                on:change=move |ev| {
                    store.send(Msg::RowSelectionToggled(id.clone()));
                    // One too many is not selected.
                    if let Some(input) = checkbox(&ev) {
                        let now = store.peek_project(|page| {
                            page.list().bulk().selected().contains(&id)
                        });
                        input.set_checked(now);
                    }
                }/>
        </label>
    }
}

fn reason_text(reason: Refusal) -> &'static str {
    match reason {
        Refusal::Edit(error) => edit_error_text(error),
        Refusal::ChangedMeanwhile => bt().edit_changed_meanwhile.title,
        Refusal::Gone => bt().card_issue_gone.title,
        Refusal::HasChildren => bt().delete_has_children.title,
        Refusal::StatusGone => bt().move_status_gone.title,
        Refusal::Other => text().refused_other,
    }
}

fn done_text(done: usize, one: &str, many: (&str, &str)) -> String {
    if done == 1 {
        one.to_owned()
    } else {
        around(many, &done.to_string())
    }
}

fn outcome(done: String, refused: Vec<Refused>) -> AnyView {
    let left = (!refused.is_empty()).then(|| {
        view! {
            <p>{move || text().refused_title}</p>
            <ul class="bulk-refused">
                {refused.into_iter().map(|refused| {
                    let reason = refused.reason;
                    view! {
                        <li><span class="key">{refused.key}</span>" "{move || reason_text(reason)}</li>
                    }
                }).collect_view()}
            </ul>
        }
    });
    view! { <p><b>{done}</b></p>{left} }.into_any()
}

/// What the last change or deletion answered.
#[component]
pub fn BulkSaidBox() -> impl IntoView {
    let store = store();
    let said = Memo::new(move |_| store.project(|page| page.list().bulk().said().cloned()));
    view! {
        <div id="bulk-said" class="bulk-said" role="status" tabindex="-1">
            {move || said.get().map(|said| match said {
                BulkSaid::Changed { done, refused } => {
                    let words = done_text(done, text().changed_one, text().changed);
                    outcome(words, refused)
                }
                BulkSaid::Deleted { done, refused } => {
                    let words = done_text(done, text().deleted_one, text().deleted);
                    outcome(words, refused)
                }
                BulkSaid::Unreachable => view! {
                    <NoticeBox notice=move || text().unreachable dot="dot signal"/>
                }.into_any(),
                BulkSaid::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
            })}
        </div>
    }
}

/// What to do with the selection, while there is one.
#[component]
pub fn BulkBar() -> impl IntoView {
    let store = store();
    let count = Memo::new(move |_| store.project(|page| page.list().bulk().selected().len()));
    // The bar is drawn once, so its buttons keep the focus.
    let any = Memo::new(move |_| count.get() > 0);
    let capped = Memo::new(move |_| store.project(|page| page.list().bulk().is_capped()));
    let sending = move || store.project(|page| page.list().bulk().is_sending());
    let button = move |msg: Msg, label: fn() -> &'static str| {
        view! {
            <button class="btn second small" type="button" disabled=sending
                on:click=move |_| store.send(msg.clone())>{label}</button>
        }
    };
    view! {
        {move || any.get().then(|| view! {
            <div class="bulk-bar" role="group" aria-label=move || text().bar_label>
                <p class="bulk-count" role="status">
                    {move || done_text(count.get(), text().selected_one, text().selected)}
                </p>
                {button(Msg::BulkChangePressed, || text().change)}
                {button(Msg::BulkDeletePressed, || bt().delete)}
                <button class="btn second small" type="button" disabled=sending
                    on:click=move |_| {
                        store.send(Msg::SelectionCleared);
                        // The bar goes away with its button.
                        request_animation_frame(|| focus(".list-select input"));
                    }>{move || text().clear}</button>
            </div>
        })}
        {move || capped.get().then(|| view! {
            <div class="bulk-capped">
                <NoticeBox notice=move || text().capped dot="dot ro"/>
            </div>
        })}
    }
}

/// The dialog open, if any.
#[component]
pub fn BulkDialogs() -> impl IntoView {
    let store = store();
    let open = Memo::new(move |_| {
        store.project(|page| {
            page.list()
                .bulk()
                .dialog()
                .map(|dialog| matches!(dialog, BulkDialog::Change(_)))
        })
    });
    // Once it closes, the focus goes to what it answered; without an answer
    // it is back on the button that opened it, or else on the table.
    Effect::new(move |was: Option<bool>| {
        let now = open.get().is_some();
        if was == Some(true) && !now {
            request_animation_frame(move || {
                if store.peek_project(|page| page.list().bulk().said().is_some()) {
                    focus("#bulk-said");
                } else if document()
                    .active_element()
                    .is_none_or(|element| element.tag_name() == "BODY")
                {
                    focus(".list-scroll");
                }
            });
        }
        now
    });
    move || {
        open.get().map(|change| {
            if change {
                view! { <ChangeDialog/> }.into_any()
            } else {
                view! { <DeletionDialog/> }.into_any()
            }
        })
    }
}

fn error_sentence(error: BulkError) -> AnyView {
    match error {
        BulkError::TooFast => view! {
            <NoticeBox notice=move || bt().too_fast dot="dot signal"/>
        }
        .into_any(),
        BulkError::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
        BulkError::NoChange | BulkError::TooMany | BulkError::NoIssues => view! {
            <p class="err">
                <i class="dot sm signal"></i>
                {move || match error {
                    BulkError::NoChange => text().no_change,
                    BulkError::TooMany => text().too_many,
                    _ => text().no_issues,
                }}
            </p>
        }
        .into_any(),
    }
}

/// Why the whole request was refused.
#[component]
fn DialogSaid() -> impl IntoView {
    let store = store();
    let error = Memo::new(move |_| store.project(|page| page.list().bulk().error()));
    view! {
        <div role="status">{move || error.get().map(error_sentence)}</div>
    }
}

/// One selector of «Cambiar»: «No cambiar», the empty choice if the field
/// has one, and its values. `None` is «No cambiar», `Some(None)` empties.
#[component]
fn Choice(
    id: &'static str,
    label: fn() -> &'static str,
    empty: Option<fn() -> &'static str>,
    options: Signal<Vec<(String, String)>>,
    chosen: Signal<Option<Option<String>>>,
    send: fn(Option<Option<String>>) -> Msg,
) -> impl IntoView {
    let store = store();
    let sending = move || store.project(|page| page.list().bulk().is_sending());
    let value = move || match chosen.get() {
        None => KEEP.to_owned(),
        Some(None) => EMPTY.to_owned(),
        Some(Some(value)) => value,
    };
    let select = NodeRef::<html::Select>::new();
    // Each option says whether it is the chosen one: they may arrive or
    // change while the dialog is open.
    let listed = move || {
        let chosen = value();
        let mut options = options.get();
        // What was chosen stays shown, even once it is no longer offered.
        if ![KEEP, EMPTY].contains(&chosen.as_str())
            && !options.iter().any(|(value, _)| *value == chosen)
        {
            options.push((chosen.clone(), "…".to_owned()));
        }
        options
            .into_iter()
            .map(|(value, name)| {
                let selected = value == chosen;
                view! { <option value=value prop:selected=selected>{name}</option> }
            })
            .collect_view()
    };
    view! {
        <div class="field">
            <label class="label" for=id>{label}</label>
            <select node_ref=select id=id class="input" disabled=sending
                on:change=move |ev| {
                    let value = event_target_value(&ev);
                    let choice = match value.as_str() {
                        KEEP => None,
                        EMPTY => Some(None),
                        _ => Some(Some(value)),
                    };
                    store.send(send(choice));
                }>
                <option value=KEEP prop:selected=move || chosen.get().is_none()>
                    {move || text().keep}
                </option>
                {empty.map(|empty| view! {
                    <option value=EMPTY prop:selected=move || chosen.get() == Some(None)>{empty}</option>
                })}
                {listed}
            </select>
        </div>
    }
}

/// A selector's choices, read from the form of «Cambiar».
fn chosen(
    read: fn(&ceiba_ui::gateway::IssuesChange) -> Option<Option<String>>,
) -> Signal<Option<Option<String>>> {
    let store = store();
    Signal::derive(move || {
        store.project(|page| match page.list().bulk().dialog() {
            Some(BulkDialog::Change(form)) => read(form.chosen()),
            _ => None,
        })
    })
}

#[component]
fn ChangeDialog() -> impl IntoView {
    let store = store();
    let count = Memo::new(move |_| store.project(|page| page.list().bulk().selected().len()));
    let title = move || done_text(count.get(), text().change_one, text().change_many);
    let form = move |read: fn(&ceiba_ui::screens::bulk::ChangeForm) -> String| {
        store.project(|page| match page.list().bulk().dialog() {
            Some(BulkDialog::Change(form)) => read(form),
            _ => String::new(),
        })
    };
    let empty = move || {
        store.project(|page| {
            matches!(page.list().bulk().dialog(), Some(BulkDialog::Change(form)) if form.is_empty())
        })
    };
    let sending = move || store.project(|page| page.list().bulk().is_sending());
    let statuses = Signal::derive(move || {
        store.project(|page| {
            page.board()
                .status_options()
                .into_iter()
                .map(|status| (status.id.0.clone(), status.name.clone()))
                .collect::<Vec<_>>()
        })
    });
    let people = Signal::derive(move || {
        store.project(|page| {
            page.assignable()
                .into_iter()
                .map(|member| (member.account_id.0.clone(), member.username.clone()))
                .collect::<Vec<_>>()
        })
    });
    let priorities = Signal::derive(move || {
        Priority::ALL
            .into_iter()
            .map(|priority| {
                (
                    priority.as_str().to_owned(),
                    priority_text(priority).to_owned(),
                )
            })
            .collect::<Vec<_>>()
    });
    let sprints = Signal::derive(move || {
        store.project(|page| {
            page.sprint_options()
                .into_iter()
                .map(|sprint| (sprint.id.clone(), sprint.name.clone()))
                .collect::<Vec<_>>()
        })
    });
    let versions = Signal::derive(move || {
        store.project(|page| {
            page.versions()
                .unreleased()
                .into_iter()
                .map(|version| (version.id.clone(), version.name.clone()))
                .collect::<Vec<_>>()
        })
    });
    view! {
        <Modal title_id="bulk-title" help_id="bulk-help" close=Msg::BulkDialogClosed>
            <form class="create" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::BulkChangeSubmitted);
            }>
                <div class="dlg-head">
                    <div>
                        <h2 id="bulk-title">{title}</h2>
                        <p id="bulk-help">{move || text().change_help}</p>
                    </div>
                    <CloseButton close=Msg::BulkDialogClosed/>
                </div>
                <div class="dlg-body">
                    <Choice id="bulk-status" label=|| bt().status empty=None options=statuses
                        chosen=chosen(|change| change.status.as_ref().map(|status| Some(status.0.clone())))
                        send=|choice| Msg::BulkStatusChosen(choice.flatten().map(StatusId))/>
                    <Choice id="bulk-assignee" label=|| bt().assignee
                        empty=Some(|| bt().unassigned) options=people
                        chosen=chosen(|change| {
                            change.assignee.as_ref()
                                .map(|account| account.as_ref().map(|account| account.0.clone()))
                        })
                        send=|choice| Msg::BulkAssigneeChosen(
                            choice.map(|account| account.map(AccountId)),
                        )/>
                    <Choice id="bulk-priority" label=|| bt().priority
                        empty=Some(|| bt().no_priority) options=priorities
                        chosen=chosen(|change| {
                            change.priority
                                .map(|priority| priority.map(|priority| priority.as_str().to_owned()))
                        })
                        send=|choice| Msg::BulkPriorityChosen(
                            choice.map(|priority| priority.as_deref().and_then(Priority::parse)),
                        )/>
                    {untrack(|| store.project(|page| page.shows_sprints())).then(|| view! {
                        <Choice id="bulk-sprint" label=|| bt().sprint
                            empty=Some(|| bt().backlog) options=sprints
                            chosen=chosen(|change| change.sprint.clone())
                            send=Msg::BulkSprintChosen/>
                    })}
                    <Choice id="bulk-version" label=|| bt().version
                        empty=Some(|| bt().no_version) options=versions
                        chosen=chosen(|change| change.version.clone())
                        send=Msg::BulkVersionChosen/>
                    <div class="field">
                        <label class="label" for="bulk-add">{move || text().add_labels}</label>
                        <input id="bulk-add" class="input" type="text" autocomplete="off"
                            aria-describedby="bulk-labels-help" readonly=sending
                            prop:value=move || form(|form| form.added().to_owned())
                            on:input=move |ev| store.send(Msg::BulkLabelsAddedTyped(event_target_value(&ev)))/>
                    </div>
                    <div class="field">
                        <label class="label" for="bulk-remove">{move || text().remove_labels}</label>
                        <input id="bulk-remove" class="input" type="text" autocomplete="off"
                            aria-describedby="bulk-labels-help" readonly=sending
                            prop:value=move || form(|form| form.removed().to_owned())
                            on:input=move |ev| store.send(Msg::BulkLabelsRemovedTyped(event_target_value(&ev)))/>
                        <p id="bulk-labels-help" class="help">{move || text().labels_help}</p>
                    </div>
                    <DialogSaid/>
                </div>
                <div class="dlg-foot">
                    <button class="btn second" type="button" disabled=sending
                        on:click=move |_| store.send(Msg::BulkDialogClosed)>{move || store.texts().cancel}</button>
                    <button class="btn go" class:idle=move || empty() && !sending() type="submit"
                        aria-disabled=move || (empty() || sending()).to_string()>
                        {move || if sending() {
                            view! { <Spinner/>{move || text().changing} }.into_any()
                        } else {
                            view! { {title} }.into_any()
                        }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn DeletionDialog() -> impl IntoView {
    let store = store();
    let count = Memo::new(move |_| store.project(|page| page.list().bulk().selected().len()));
    let sending = move || store.project(|page| page.list().bulk().is_sending());
    let detail = move || {
        // The words of deleting one issue, in singular or plural.
        let gone = if count.get() == 1 {
            bt().delete_confirm.detail
        } else {
            text().delete_many
        };
        format!("{gone} {}", text().keeps_parents)
    };
    view! {
        <Modal title_id="bulk-title" help_id="bulk-help" close=Msg::BulkDialogClosed>
            <div class="create">
                <div class="dlg-head">
                    <div>
                        <h2 id="bulk-title">
                            {move || done_text(count.get(), text().delete_title_one, text().delete_title)}
                        </h2>
                        <p id="bulk-help">{detail}</p>
                    </div>
                    <CloseButton close=Msg::BulkDialogClosed/>
                </div>
                <div class="dlg-body">
                    <DialogSaid/>
                </div>
                <div class="dlg-foot">
                    <button class="btn second" type="button" disabled=sending
                        on:click=move |_| store.send(Msg::BulkDialogClosed)>{move || store.texts().cancel}</button>
                    <button class="btn go" type="button" aria-disabled=move || sending().to_string()
                        on:click=move |_| store.send(Msg::BulkDeleteConfirmed)>
                        {move || if sending() {
                            view! { <Spinner/>{move || bt().deleting} }.into_any()
                        } else {
                            view! { {move || bt().delete_confirm_button} }.into_any()
                        }}
                    </button>
                </div>
            </div>
        </Modal>
    }
}
