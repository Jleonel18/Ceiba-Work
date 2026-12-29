//! The sprints of a project and their create/edit dialog (E6-1).

use ceiba_ui::gateway::{ProjectId, Sprint, SprintState};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::sprints::{SprintFormError, SprintFormNotice, SprintStartNotice};
use ceiba_ui::{Msg, Route};
use leptos::ev;
use leptos::html;
use leptos::prelude::*;

use super::dialogs::{CloseButton, Modal};
use super::{FailureNotice, NoticeBox, PlusIcon, Spinner, store};
use crate::address;
use crate::texts::{Notice, SprintsTexts, Texts};
use crate::time;

/// The dates of a sprint row: both as a range, one alone with whether it is
/// the start or the end, or «Sin fechas». `civil` formats one date.
fn dates_text(
    start: Option<&str>,
    end: Option<&str>,
    texts: &SprintsTexts,
    civil: impl Fn(&str) -> String,
) -> String {
    match (start, end) {
        (Some(start), Some(end)) => format!("{} – {}", civil(start), civil(end)),
        (Some(start), None) => format!("{} {}", texts.from, civil(start)),
        (None, Some(end)) => format!("{} {}", texts.until, civil(end)),
        (None, None) => texts.no_dates.to_owned(),
    }
}

/// The state of a sprint row. A closed sprint is never listed (D52).
fn state_text(state: SprintState, texts: &SprintsTexts) -> &'static str {
    match state {
        SprintState::Planned => texts.planned,
        SprintState::Active => texts.active,
        SprintState::Closed => "",
    }
}

/// Whether the browser holds a date it could not read: a date input then
/// reports an empty value, which would clear the date if it were sent.
fn unreadable(input: &NodeRef<html::Input>) -> bool {
    input
        .get()
        .is_some_and(|input| input.validity().bad_input())
}

#[component]
pub fn SprintsTab() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let manages = move || store.project(|page| page.manages_planning());
    let can_create =
        move || manages() && store.project(|page| matches!(page.sprints(), Loadable::Loaded(_)));
    // Opened by its address in a continuous board: the sprints are kept,
    // and the board is where to go (E5-3, D100).
    let continuous = Memo::new(move |_| store.project(|page| !page.shows_sprints()));
    let board = move || {
        let project = store.project(|page| page.project().id.0.clone());
        Route::Project(ProjectId(project))
    };
    let list = move || {
        match store.project(|page| page.sprints().clone()) {
        Loadable::Loading => view! {
            <div class="tray loading" aria-busy="true">"…"</div>
        }
        .into_any(),
        Loadable::Failed => view! {
            <div class="failed">
                <NoticeBox notice=move || t().unexpected dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetrySprintsPressed)>
                    {move || t().retry}
                </button>
            </div>
        }
        .into_any(),
        Loadable::Loaded(sprints) => view! {
            <ul class="sprint-list">
                {sprints.into_iter().map(|sprint| view! { <SprintRow sprint manages=manages/> }).collect_view()}
            </ul>
        }
        .into_any(),
    }
    };
    view! {
        <section class="section sprint-section">
            <div class="section-head">
                <h2>{move || t().sprints.tab}</h2>
                {move || (manages() && !continuous.get()).then(|| view! {
                    <button class="btn go" type="button" disabled=move || !can_create()
                        on:click=move |_| store.send(Msg::NewSprintPressed)>
                        <PlusIcon/>{move || t().sprints.create}
                    </button>
                })}
            </div>
            {move || store.project(|page| page.sprint_notice()).map(|notice| {
                let says = move |words: fn(&Texts) -> Notice| {
                    view! { <NoticeBox notice=move || words(t()) dot="dot signal"/> }.into_any()
                };
                match notice {
                    SprintStartNotice::DatesRequired => says(|t| t.sprints.dates_required),
                    SprintStartNotice::AnotherSprintActive => says(|t| t.sprints.another_sprint_active),
                    SprintStartNotice::BoardWithoutSprints => {
                        says(|t| t.sprints.board_without_sprints)
                    }
                    SprintStartNotice::AlreadyActive => says(|t| t.sprints.already_active),
                    SprintStartNotice::ChangedMeanwhile => says(|t| t.sprints.changed_meanwhile),
                    SprintStartNotice::Unreachable => says(|t| t.sprints.unreachable),
                    SprintStartNotice::Closed | SprintStartNotice::AlreadyClosed => {
                        says(|t| t.sprints.start_closed)
                    }
                    SprintStartNotice::NotActive => says(|t| t.sprints.not_active),
                    SprintStartNotice::DestinationNotPlanned => {
                        says(|t| t.sprints.destination_not_planned)
                    }
                    SprintStartNotice::Failed(failure) => {
                        view! { <FailureNotice failure=failure/> }.into_any()
                    }
                }
            })}
            <div class="status" role="status">
                {move || if continuous.get() {
                    view! {
                        <NoticeBox notice=move || t().sprints.continuous dot="dot ro"/>
                        <a class="btn second" href=move || address::path(&board())
                            on:click=move |ev: ev::MouseEvent| {
                                if address::plain_click(&ev) {
                                    ev.prevent_default();
                                    store.send(Msg::Navigate(board()));
                                }
                            }>
                            {move || t().sprints.go_to_board}
                        </a>
                    }
                    .into_any()
                } else {
                    list().into_any()
                }}
            </div>
        </section>
        {move || (!continuous.get()).then(|| view! {
            <SprintDialog/>
            <SprintStartDialog/>
            <SprintCloseDialog/>
        })}
    }
}

#[component]
fn SprintRow(
    sprint: Sprint,
    manages: impl Fn() -> bool + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let store = store();
    let name = sprint.name.clone();
    let id = sprint.id.clone();
    let row_id = id.clone();
    let date_range = move || {
        let language = store.with(|app| app.language());
        dates_text(
            sprint.start_date.as_deref(),
            sprint.end_date.as_deref(),
            &store.texts().sprints,
            |date| time::civil(date, language),
        )
    };
    let state = move || state_text(sprint.state, &store.texts().sprints);
    view! {
        <li class="sprint-card">
            <div class="sprint-info">
                <h3>{name}</h3>
                <p class="sprint-dates">{date_range}</p>
                <span class="sprint-state">{state}</span>
            </div>
            {move || {
                let id = row_id.clone();
                let edit_id = id.clone();
                let close_id = id.clone();
                manages().then(|| view! {
                    <div class="sprint-actions">
                        { (sprint.state == SprintState::Planned).then(|| view! {
                            <button class="btn second" type="button" on:click=move |_| store.send(Msg::StartSprintPressed(id.clone()))>
                                {move || store.texts().sprints.start_action}
                            </button>
                        })}
                        { (sprint.state == SprintState::Active).then(|| view! {
                            <button class="btn second" type="button" on:click=move |_| store.send(Msg::CloseSprintPressed(close_id.clone()))>
                                {move || store.texts().sprints.close_action}
                            </button>
                        })}
                        <button class="btn second" type="button" on:click=move |_| store.send(Msg::EditSprintPressed(edit_id.clone()))>
                            {move || store.texts().board.edit}
                        </button>
                    </div>
                })
            }}
        </li>
    }
}

#[component]
fn SprintDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let form = move || store.project(|page| page.sprint_form().cloned());
    let sending = move || form().is_some_and(|form| form.is_sending());
    let error = move || form().and_then(|form| form.error());
    let input_value = move |read: fn(&ceiba_ui::screens::sprints::SprintForm) -> &str| {
        move || {
            form()
                .map(|form| read(&form).to_owned())
                .unwrap_or_default()
        }
    };
    let name = input_value(|form| form.name());
    let goal = input_value(|form| form.goal());
    let start_date = input_value(|form| form.start_date());
    let end_date = input_value(|form| form.end_date());
    let title = move || {
        if form().is_some_and(|form| form.is_editing()) {
            t().sprints.edit_title
        } else {
            t().sprints.new_title
        }
    };
    let error_text = move |error| match error {
        SprintFormError::NameMissing => t().name_missing,
        SprintFormError::NameTooLong => t().sprints.name_too_long,
        SprintFormError::GoalTooLong => t().sprints.goal_too_long,
        SprintFormError::DatesReversed => t().sprints.dates_reversed,
        SprintFormError::DateMalformed => t().sprints.date_malformed,
        SprintFormError::DatesRequired => t().sprints.active_dates_required,
    };
    let notice = move || form().and_then(|form| form.notice());
    let start_input = NodeRef::<html::Input>::new();
    let end_input = NodeRef::<html::Input>::new();
    let submit = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        if unreadable(&start_input) || unreadable(&end_input) {
            store.send(Msg::SprintDateUnreadable);
        } else {
            store.send(Msg::SprintSubmitted);
        }
    };
    // Only whether it is open: the dialog is drawn once, not again with each
    // letter, which would close it and take the focus to its first field.
    let open = Memo::new(move |_| store.project(|page| page.sprint_form().is_some()));
    move || {
        open.get().then(|| view! {
            <Modal title_id="sprint-title" help_id="sprint-help" close=Msg::SprintDialogClosed>
                <form class="create" novalidate on:submit=submit>
                    <div class="dlg-head">
                        <div>
                            <h2 id="sprint-title">{title}</h2>
                            <p id="sprint-help">{move || t().sprints.tab}</p>
                        </div>
                        <CloseButton close=Msg::SprintDialogClosed/>
                    </div>
                    <div class="dlg-body">
                        <div class="field">
                            <label class="label" for="sprint-name">{move || t().name}</label>
                            <input id="sprint-name" class="input" autocomplete="off" autofocus
                                aria-invalid=move || (error() == Some(SprintFormError::NameMissing) || error() == Some(SprintFormError::NameTooLong)).to_string()
                                aria-describedby="sprint-name-error" readonly=sending prop:value=name
                                on:input=move |ev| store.send(Msg::SprintNameTyped(event_target_value(&ev)))/>
                            <div id="sprint-name-error">
                                {move || error().filter(|error| matches!(error, SprintFormError::NameMissing | SprintFormError::NameTooLong))
                                    .map(|error| view! { <p class="err"><i class="dot sm signal"></i>{error_text(error)}</p> })}
                            </div>
                        </div>
                        <div class="field">
                            <label class="label" for="sprint-goal">{move || t().sprints.goal}</label>
                            <textarea id="sprint-goal" class="input area" rows="4" readonly=sending
                                aria-invalid=move || (error() == Some(SprintFormError::GoalTooLong)).to_string()
                                aria-describedby="sprint-goal-error" prop:value=goal
                                on:input=move |ev| store.send(Msg::SprintGoalTyped(event_target_value(&ev)))></textarea>
                            <div id="sprint-goal-error">
                                {move || (error() == Some(SprintFormError::GoalTooLong)).then(|| view! {
                                    <p class="err"><i class="dot sm signal"></i>{move || error_text(SprintFormError::GoalTooLong)}</p>
                                })}
                            </div>
                        </div>
                        <div class="sprint-date-fields">
                            <div class="field">
                                <label class="label" for="sprint-start">{move || t().sprints.start}</label>
                                <input id="sprint-start" class="input" type="date" readonly=sending node_ref=start_input
                                    aria-invalid=move || (error() == Some(SprintFormError::DateMalformed) || error() == Some(SprintFormError::DatesReversed) || error() == Some(SprintFormError::DatesRequired)).to_string()
                                    aria-describedby="sprint-date-error" prop:value=start_date
                                    on:input=move |ev| store.send(Msg::SprintStartDateTyped(event_target_value(&ev)))/>
                            </div>
                            <div class="field">
                                <label class="label" for="sprint-end">{move || t().sprints.end}</label>
                                <input id="sprint-end" class="input" type="date" readonly=sending node_ref=end_input
                                    aria-invalid=move || (error() == Some(SprintFormError::DateMalformed) || error() == Some(SprintFormError::DatesReversed) || error() == Some(SprintFormError::DatesRequired)).to_string()
                                    aria-describedby="sprint-date-error" prop:value=end_date
                                    on:input=move |ev| store.send(Msg::SprintEndDateTyped(event_target_value(&ev)))/>
                            </div>
                        </div>
                        <div id="sprint-date-error">
                            {move || error().filter(|error| matches!(error, SprintFormError::DatesReversed | SprintFormError::DateMalformed | SprintFormError::DatesRequired))
                                .map(|error| view! { <p class="err"><i class="dot sm signal"></i>{error_text(error)}</p> })}
                        </div>
                        {move || notice().map(|notice| match notice {
                            SprintFormNotice::ChangedMeanwhile => view! {
                                <NoticeBox notice=move || t().sprints.changed_meanwhile dot="dot signal"/>
                            }.into_any(),
                            SprintFormNotice::Unreachable => view! {
                                <NoticeBox notice=move || t().sprints.unreachable dot="dot signal"/>
                            }.into_any(),
                            SprintFormNotice::Closed => view! {
                                <NoticeBox notice=move || t().sprints.closed dot="dot signal"/>
                            }.into_any(),
                            SprintFormNotice::Failed(failure) => view! {
                                <FailureNotice failure=failure/>
                            }.into_any(),
                        })}
                    </div>
                    <div class="dlg-foot">
                        <button class="btn second" type="button" disabled=sending
                            on:click=move |_| store.send(Msg::SprintDialogClosed)>{move || t().cancel}</button>
                        <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                            {move || if sending() {
                                view! { <Spinner/>{move || t().board.saving} }.into_any()
                            } else {
                                view! { {move || t().board.save} }.into_any()
                            }}
                        </button>
                    </div>
                </form>
            </Modal>
        })
    }
}

#[component]
fn SprintStartDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let confirmation = move || store.project(|page| page.sprint_start().cloned());
    let sending = move || confirmation().is_some_and(|confirmation| confirmation.is_sending());
    // Drawn once per sprint, not again with each message.
    let starting = Memo::new(move |_| {
        store.project(|page| page.sprint_start().map(|start| start.sprint().clone()))
    });
    move || {
        starting.get().map(|sprint| {
            let name = sprint.name.clone();
            let dates = move || {
                let language = store.with(|app| app.language());
                dates_text(
                    sprint.start_date.as_deref(),
                    sprint.end_date.as_deref(),
                    &store.texts().sprints,
                    |date| time::civil(date, language),
                )
            };
            view! {
                <Modal title_id="sprint-start-title" help_id="sprint-start-help" close=Msg::SprintStartCancelled>
                    <div class="create">
                        <div class="dlg-head">
                            <div>
                                <h2 id="sprint-start-title">{move || t().sprints.start_title}</h2>
                                <p>{move || t().sprints.tab}</p>
                            </div>
                            <CloseButton close=Msg::SprintStartCancelled/>
                        </div>
                        // The dialog is described by what it starts: the name and dates.
                        <div class="dlg-body" id="sprint-start-help">
                            <p class="sprint-start-name">{name}</p>
                            <p class="sprint-dates">{dates}</p>
                        </div>
                        <div class="dlg-foot">
                            <button class="btn second" type="button" disabled=sending
                                on:click=move |_| store.send(Msg::SprintStartCancelled)>{move || t().cancel}</button>
                            <button class="btn go" type="button" disabled=sending
                                on:click=move |_| store.send(Msg::SprintStartConfirmed)>
                                {move || if sending() {
                                    view! { <Spinner/>{move || t().board.saving} }.into_any()
                                } else {
                                    view! { {move || t().sprints.start_sprint} }.into_any()
                                }}
                            </button>
                        </div>
                    </div>
                </Modal>
            }
        })
    }
}

/// The confirmation of closing the active sprint (E6-3, D56): its name, and
/// where its unfinished issues go, the backlog or a planned sprint.
#[component]
fn SprintCloseDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let confirmation = move || store.project(|page| page.sprint_close().cloned());
    let sending = move || confirmation().is_some_and(|confirmation| confirmation.is_sending());
    let destinations = move || {
        store.project(|page| {
            page.close_destinations()
                .into_iter()
                .map(|sprint| (sprint.id.clone(), sprint.name.clone()))
                .collect::<Vec<_>>()
        })
    };
    let chosen = move || {
        confirmation()
            .and_then(|confirmation| confirmation.move_to().map(str::to_owned))
            .unwrap_or_default()
    };
    // Drawn once per sprint: choosing where its issues go never redraws it.
    let closing = Memo::new(move |_| {
        store.project(|page| page.sprint_close().map(|close| close.sprint().name.clone()))
    });
    move || {
        closing.get().map(|name| {
            view! {
                <Modal title_id="sprint-close-title" help_id="sprint-close-help" close=Msg::SprintCloseCancelled>
                    <div class="create">
                        <div class="dlg-head">
                            <div>
                                <h2 id="sprint-close-title">{move || t().sprints.close_title}</h2>
                                <p>{move || t().sprints.tab}</p>
                            </div>
                            <CloseButton close=Msg::SprintCloseCancelled/>
                        </div>
                        <div class="dlg-body">
                            <p class="sprint-start-name">{name}</p>
                            <p class="help" id="sprint-close-help">{move || t().sprints.close_help}</p>
                            <div class="field">
                                <label class="label" for="sprint-close-to">{move || t().sprints.move_to}</label>
                                <select id="sprint-close-to" class="input" disabled=sending
                                    prop:value=chosen
                                    on:change=move |ev| {
                                        let value = event_target_value(&ev);
                                        store.send(Msg::SprintCloseDestinationChosen((!value.is_empty()).then_some(value)));
                                    }>
                                    <option value="">{move || t().sprints.backlog}</option>
                                    {move || destinations().into_iter().map(|(id, name)| view! {
                                        <option value=id>{name}</option>
                                    }).collect_view()}
                                </select>
                            </div>
                        </div>
                        <div class="dlg-foot">
                            <button class="btn second" type="button" disabled=sending
                                on:click=move |_| store.send(Msg::SprintCloseCancelled)>{move || t().cancel}</button>
                            <button class="btn go" type="button" disabled=sending
                                on:click=move |_| store.send(Msg::SprintCloseConfirmed)>
                                {move || if sending() {
                                    view! { <Spinner/>{move || t().board.saving} }.into_any()
                                } else {
                                    view! { {move || t().sprints.close_sprint} }.into_any()
                                }}
                            </button>
                        </div>
                    </div>
                </Modal>
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use ceiba_ui::gateway::SprintState;
    use ceiba_ui::language::Language;

    use super::{dates_text, state_text};
    use crate::texts;

    /// Stands in for the browser's date format, which needs JavaScript.
    fn civil(date: &str) -> String {
        format!("[{date}]")
    }

    #[test]
    fn a_row_shows_both_dates_as_a_range() {
        let texts = &texts::of(Language::Spanish).sprints;
        assert_eq!(
            dates_text(Some("2026-12-01"), Some("2026-12-14"), texts, civil),
            "[2026-12-01] – [2026-12-14]"
        );
    }

    #[test]
    fn a_single_date_says_whether_it_is_the_start_or_the_end() {
        let spanish = &texts::of(Language::Spanish).sprints;
        assert_eq!(
            dates_text(Some("2026-12-01"), None, spanish, civil),
            "Desde [2026-12-01]"
        );
        assert_eq!(
            dates_text(None, Some("2026-12-14"), spanish, civil),
            "Hasta [2026-12-14]"
        );
        let english = &texts::of(Language::English).sprints;
        assert_eq!(
            dates_text(None, Some("2026-12-14"), english, civil),
            "Until [2026-12-14]"
        );
    }

    #[test]
    fn a_row_without_dates_says_so() {
        assert_eq!(
            dates_text(None, None, &texts::of(Language::Spanish).sprints, civil),
            "Sin fechas"
        );
        assert_eq!(
            dates_text(None, None, &texts::of(Language::English).sprints, civil),
            "No dates"
        );
    }

    #[test]
    fn the_state_is_named_in_each_language() {
        let spanish = &texts::of(Language::Spanish).sprints;
        assert_eq!(state_text(SprintState::Planned, spanish), "Planificado");
        assert_eq!(state_text(SprintState::Active, spanish), "Activo");
        let english = &texts::of(Language::English).sprints;
        assert_eq!(state_text(SprintState::Planned, english), "Planned");
    }

    #[test]
    fn start_sprint_copy_is_translated_in_both_languages() {
        let spanish = &texts::of(Language::Spanish).sprints;
        assert_eq!(spanish.start_action, "Iniciar");
        assert_eq!(spanish.start_title, "Iniciar sprint");
        assert_eq!(spanish.start_sprint, "Iniciar sprint");
        assert_eq!(
            spanish.dates_required.title,
            "Ponle fecha de inicio y de fin antes de iniciarlo."
        );
        assert_eq!(
            spanish.another_sprint_active.title,
            "Ya hay un sprint activo en este proyecto. Ciérralo antes de iniciar otro. Volvimos a cargar la lista."
        );
        assert_eq!(
            spanish.already_active.title,
            "Este sprint ya está activo. Volvimos a cargar la lista."
        );
        assert_eq!(
            spanish.start_closed.title,
            "Este sprint ya está cerrado. Volvimos a cargar la lista."
        );
        assert_eq!(
            spanish.active_dates_required,
            "Un sprint activo necesita fecha de inicio y de fin."
        );

        let english = &texts::of(Language::English).sprints;
        assert_eq!(english.start_action, "Start");
        assert_eq!(english.start_title, "Start sprint");
        assert_eq!(english.start_sprint, "Start sprint");
        assert_eq!(
            english.dates_required.title,
            "Give it a start and end date before starting it."
        );
        assert_eq!(
            english.another_sprint_active.title,
            "There's already an active sprint in this project. Close it before starting another. We reloaded the list."
        );
        assert_eq!(
            english.already_active.title,
            "This sprint is already active. We reloaded the list."
        );
        assert_eq!(
            english.start_closed.title,
            "This sprint is already closed. We reloaded the list."
        );
        assert_eq!(
            english.active_dates_required,
            "An active sprint needs a start and end date."
        );
    }
}
