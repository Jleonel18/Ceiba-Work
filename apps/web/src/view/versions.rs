//! The versions of a project (E7-1, D84): the list, the dialog that creates
//! or edits one, the confirmation of releasing one, and its release notes
//! (E7-2, D85). The rows are those of the sprints (`sprints.rs`).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{IssueType, Version, VersionState};
use ceiba_ui::language::Language;
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::release_notes::{NotesView, ReleaseNotes};
use ceiba_ui::screens::versions::{VersionField, VersionForm, VersionFormError, VersionNotice};
use leptos::ev;
use leptos::html;
use leptos::prelude::*;

use super::dialogs::{CloseButton, Modal};
use super::{FailureNotice, NoticeBox, PlusIcon, Spinner, store};
use crate::texts::{Notice, Texts, VersionsTexts};
use crate::time;

/// The date of a row: when it was released, or when it is expected.
/// `civil` formats a date, and `instant` a moment.
fn date_text(
    version: &Version,
    texts: &VersionsTexts,
    civil: impl Fn(&str) -> String,
    instant: impl Fn(&str) -> String,
) -> String {
    match (
        version.released_at.as_deref(),
        version.release_date.as_deref(),
    ) {
        (Some(at), _) => format!("{} {}", texts.released_on, instant(at)),
        (None, Some(date)) => format!("{} {}", texts.expected_on, civil(date)),
        (None, None) => texts.no_date.to_owned(),
    }
}

fn error_text(error: VersionFormError, t: &Texts) -> &'static str {
    match error {
        VersionFormError::NameMissing => t.name_missing,
        VersionFormError::NameTooLong => t.versions.name_too_long,
        VersionFormError::NameInvalidCharacter => t.versions.name_invalid_character,
        VersionFormError::NameTaken => t.versions.name_taken,
        VersionFormError::DescriptionTooLong => t.versions.description_too_long,
        VersionFormError::DescriptionInvalidCharacter => t.versions.description_invalid_character,
        VersionFormError::DateMalformed => t.versions.date_malformed,
    }
}

/// What an answer said that belongs to no field, in the dialog or above the
/// list.
#[component]
fn Said(notice: VersionNotice) -> impl IntoView {
    let store = store();
    let says = move |words: fn(&Texts) -> Notice| {
        view! { <NoticeBox notice=move || words(store.texts()) dot="dot signal"/> }.into_any()
    };
    match notice {
        VersionNotice::ChangedMeanwhile => says(|t| t.versions.changed_meanwhile),
        VersionNotice::AlreadyReleased => says(|t| t.versions.already_released),
        VersionNotice::OpenIssues => says(|t| t.versions.open_issues),
        VersionNotice::DestinationNotUnreleased => says(|t| t.versions.destination_not_unreleased),
        VersionNotice::Unreachable => says(|t| t.versions.unreachable),
        VersionNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
    }
}

#[component]
pub fn VersionsTab() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let manages = move || store.project(|page| page.manages_planning());
    let can_create =
        move || store.project(|page| matches!(page.versions().list(), Loadable::Loaded(_)));
    let list = move || {
        match store.project(|page| page.versions().list().clone()) {
        Loadable::Loading => view! {
            <div class="tray loading" aria-busy="true">"…"</div>
        }
        .into_any(),
        Loadable::Failed => view! {
            <div class="failed">
                <NoticeBox notice=move || t().unexpected dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryVersionsPressed)>
                    {move || t().retry}
                </button>
            </div>
        }
        .into_any(),
        Loadable::Loaded(versions) if versions.is_empty() => view! {
            <p class="help">{move || t().versions.empty}</p>
        }
        .into_any(),
        Loadable::Loaded(_) => {
            let versions: Vec<Version> =
                store.project(|page| page.versions().in_order().into_iter().cloned().collect());
            view! {
                <ul class="sprint-list">
                    {versions.into_iter().map(|version| view! { <VersionRow version manages=manages/> }).collect_view()}
                </ul>
            }
            .into_any()
        }
    }
    };
    view! {
        <section class="section sprint-section">
            <div class="section-head">
                <h2>{move || t().versions.tab}</h2>
                {move || manages().then(|| view! {
                    <button class="btn go" type="button" disabled=move || !can_create()
                        on:click=move |_| store.send(Msg::NewVersionPressed)>
                        <PlusIcon/>{move || t().versions.create}
                    </button>
                })}
            </div>
            {move || store.project(|page| page.versions().notice()).map(|notice| view! { <Said notice/> })}
            <div class="status" role="status">{list}</div>
        </section>
        <VersionDialog/>
        <ReleaseDialog/>
        <NotesDialog/>
    }
}

#[component]
fn VersionRow(
    version: Version,
    manages: impl Fn() -> bool + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let store = store();
    let released = version.state == VersionState::Released;
    let name = version.name.clone();
    let description = version.description.clone();
    let id = version.id.clone();
    let notes_id = version.id.clone();
    let date = move || {
        let language: Language = store.with(|app| app.language());
        date_text(
            &version,
            &store.texts().versions,
            |date| time::civil(date, language),
            |at| time::local(at, language, false),
        )
    };
    let state = move || {
        if released {
            store.texts().versions.released
        } else {
            store.texts().versions.unreleased
        }
    };
    view! {
        <li class="sprint-card">
            <div class="sprint-info">
                <h3>{name}</h3>
                {description.map(|text| view! { <p class="version-about">{text}</p> })}
                <p class="sprint-dates">{date}</p>
                <span class="sprint-state">{state}</span>
            </div>
            <div class="sprint-actions">
                {move || (manages() && !released).then(|| {
                    let release_id = id.clone();
                    let edit_id = id.clone();
                    view! {
                        <button class="btn second" type="button" on:click=move |_| store.send(Msg::ReleaseVersionPressed(release_id.clone()))>
                            {move || store.texts().versions.release}
                        </button>
                        <button class="btn second" type="button" on:click=move |_| store.send(Msg::EditVersionPressed(edit_id.clone()))>
                            {move || store.texts().board.edit}
                        </button>
                    }
                })}
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::ReleaseNotesPressed(notes_id.clone()))>
                    {move || store.texts().versions.notes}
                </button>
            </div>
        </li>
    }
}

#[component]
fn VersionDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let form = move || store.project(|page| page.versions().form().cloned());
    let sending = move || form().is_some_and(|form| form.is_sending());
    let error = move |field: VersionField| {
        form()
            .and_then(|form| form.error())
            .filter(|error| error.field() == field)
    };
    let value = move |read: fn(&VersionForm) -> &str| {
        move || {
            form()
                .map(|form| read(&form).to_owned())
                .unwrap_or_default()
        }
    };
    let name = value(|form| form.name());
    let description = value(|form| form.description());
    let date = value(|form| form.release_date());
    let title = move || {
        if form().is_some_and(|form| form.is_editing()) {
            t().versions.edit_title
        } else {
            t().versions.new_title
        }
    };
    let invalid = move |field| error(field).is_some().to_string();
    let said = move |field| {
        error(field).map(|error| {
            view! { <p class="err"><i class="dot sm signal"></i>{error_text(error, t())}</p> }
        })
    };
    let date_input = NodeRef::<html::Input>::new();
    let submit = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        // A date input that cannot be read reports an empty value, which
        // would clear the date if it were sent.
        let unreadable = date_input
            .get()
            .is_some_and(|input| input.validity().bad_input());
        store.send(if unreadable {
            Msg::VersionDateUnreadable
        } else {
            Msg::VersionSubmitted
        });
    };
    // Only whether it is open: the dialog is drawn once, not again with each
    // letter (D67).
    let open = Memo::new(move |_| store.project(|page| page.versions().form().is_some()));
    move || {
        open.get().then(|| view! {
            <Modal title_id="version-title" help_id="version-help" close=Msg::VersionDialogClosed>
                <form class="create" novalidate on:submit=submit>
                    <div class="dlg-head">
                        <div>
                            <h2 id="version-title">{title}</h2>
                            <p id="version-help">{move || t().versions.tab}</p>
                        </div>
                        <CloseButton close=Msg::VersionDialogClosed/>
                    </div>
                    <div class="dlg-body">
                        <div class="field">
                            <label class="label" for="version-name">{move || t().name}</label>
                            <input id="version-name" class="input" autocomplete="off" autofocus readonly=sending
                                aria-invalid=move || invalid(VersionField::Name)
                                aria-describedby="version-name-error" prop:value=name
                                on:input=move |ev| store.send(Msg::VersionNameTyped(event_target_value(&ev)))/>
                            <div id="version-name-error">{move || said(VersionField::Name)}</div>
                        </div>
                        <div class="field">
                            <label class="label" for="version-description">{move || t().versions.description}</label>
                            <textarea id="version-description" class="input area" rows="4" readonly=sending
                                aria-invalid=move || invalid(VersionField::Description)
                                aria-describedby="version-description-error" prop:value=description
                                on:input=move |ev| store.send(Msg::VersionDescriptionTyped(event_target_value(&ev)))></textarea>
                            <div id="version-description-error">{move || said(VersionField::Description)}</div>
                        </div>
                        <div class="field">
                            <label class="label" for="version-date">{move || t().versions.release_date}</label>
                            <input id="version-date" class="input" type="date" readonly=sending node_ref=date_input
                                aria-invalid=move || invalid(VersionField::ReleaseDate)
                                aria-describedby="version-date-error" prop:value=date
                                on:input=move |ev| store.send(Msg::VersionDateTyped(event_target_value(&ev)))/>
                            <div id="version-date-error">{move || said(VersionField::ReleaseDate)}</div>
                        </div>
                        {move || form().and_then(|form| form.notice()).map(|notice| view! { <Said notice/> })}
                    </div>
                    <div class="dlg-foot">
                        <button class="btn second" type="button" disabled=sending
                            on:click=move |_| store.send(Msg::VersionDialogClosed)>{move || t().cancel}</button>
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

/// The confirmation of releasing a version: its name, and where its open
/// issues go, another unreleased version or none.
#[component]
fn ReleaseDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let releasing = move || store.project(|page| page.versions().releasing().cloned());
    let sending = move || releasing().is_some_and(|releasing| releasing.is_sending());
    let destinations = move || {
        store.project(|page| {
            page.versions()
                .destinations()
                .into_iter()
                .map(|version| (version.id.clone(), version.name.clone()))
                .collect::<Vec<_>>()
        })
    };
    let chosen = move || {
        releasing()
            .and_then(|releasing| releasing.move_to().map(str::to_owned))
            .unwrap_or_default()
    };
    // Not when the rules of the project prevent open issues (E2-6).
    let asks = Memo::new(move |_| store.project(|page| page.asks_release_destination()));
    let asks = move || asks.get();
    // Drawn once per version: choosing where its issues go never redraws it.
    let name = Memo::new(move |_| {
        store.project(|page| {
            page.versions()
                .releasing()
                .map(|releasing| releasing.version().name.clone())
        })
    });
    move || {
        name.get().map(|name| view! {
            <Modal title_id="release-title" help_id="release-help" close=Msg::ReleaseCancelled>
                <div class="create">
                    <div class="dlg-head">
                        <div>
                            <h2 id="release-title">{move || t().versions.release_title}</h2>
                            <p>{move || t().versions.tab}</p>
                        </div>
                        <CloseButton close=Msg::ReleaseCancelled/>
                    </div>
                    <div class="dlg-body">
                        <p class="sprint-start-name">{name}</p>
                        <p class="help" id="release-help">{move || if asks() {
                            t().versions.release_help
                        } else {
                            t().versions.release_help_finished
                        }}</p>
                        {move || asks().then(|| view! {
                        <div class="field">
                            <label class="label" for="release-to">{move || t().versions.move_to}</label>
                            <select id="release-to" class="input" disabled=sending prop:value=chosen
                                on:change=move |ev| {
                                    let value = event_target_value(&ev);
                                    store.send(Msg::ReleaseDestinationChosen((!value.is_empty()).then_some(value)));
                                }>
                                <option value="">{move || t().versions.none}</option>
                                {move || destinations().into_iter().map(|(id, name)| view! {
                                    <option value=id>{name}</option>
                                }).collect_view()}
                            </select>
                        </div>
                        })}
                    </div>
                    <div class="dlg-foot">
                        <button class="btn second" type="button" disabled=sending
                            on:click=move |_| store.send(Msg::ReleaseCancelled)>{move || t().cancel}</button>
                        <button class="btn go" type="button" disabled=sending
                            on:click=move |_| store.send(Msg::ReleaseConfirmed)>
                            {move || if sending() {
                                view! { <Spinner/>{move || t().board.saving} }.into_any()
                            } else {
                                view! { {move || t().versions.release_title} }.into_any()
                            }}
                        </button>
                    </div>
                </div>
            </Modal>
        })
    }
}

/// The heading of a group of the notes.
fn group_name(issue_type: IssueType, texts: &Texts) -> &'static str {
    let names = texts.versions.notes_groups;
    match issue_type {
        IssueType::Epic => names[0],
        IssueType::Story => names[1],
        IssueType::Task => names[2],
        IssueType::Bug => names[3],
        // Never in the notes: it goes with its parent (D84).
        IssueType::Subtask => texts.board.issue_types[4],
    }
}

/// How many issues a draft leaves out, if any.
fn left_text(left: usize, texts: &VersionsTexts) -> Option<String> {
    match left {
        0 => None,
        1 => Some(texts.notes_left_one.to_owned()),
        left => Some(texts.notes_left.replace("{n}", &left.to_string())),
    }
}

/// The release notes of a version, to read and to copy (E7-2, D85).
#[component]
fn NotesDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    // Drawn once while it is open, and its content again only when it
    // changes: whoever is selecting the text keeps the selection.
    let open = Memo::new(move |_| store.project(|page| page.release_notes().is_some()));
    let notes = Memo::new(move |_| store.project(|page| page.release_notes()));
    let released_on = move |notes: &ReleaseNotes| {
        let language: Language = store.with(|app| app.language());
        let at = notes.version.released_at.as_deref()?;
        let date = time::local(at, language, false);
        Some(format!("{} {date}", t().versions.released_on))
    };
    let markdown = move || match notes.get() {
        Some(NotesView::Ready(notes)) if !notes.is_empty() => {
            let project = store.project(|page| page.project().name.clone());
            let texts = t();
            let date = released_on(&notes);
            Some(notes.markdown(
                &project,
                |issue_type| group_name(issue_type, texts),
                date.as_deref(),
            ))
        }
        _ => None,
    };
    let copied = move || {
        let text = markdown()?;
        store.project(|page| page.versions().notes_copied(&text))
    };
    let content = move || {
        match notes.get() {
        None => ().into_any(),
        Some(NotesView::Loading) => view! {
            <div class="tray loading" aria-busy="true">"…"</div>
        }
        .into_any(),
        Some(NotesView::Failed) => view! {
            <div class="failed">
                <NoticeBox notice=move || t().unexpected dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryReleaseNotesPressed)>
                    {move || t().retry}
                </button>
            </div>
        }
        .into_any(),
        Some(NotesView::Ready(notes)) => {
            let empty = notes.is_empty();
            let draft = notes.is_draft();
            let left = if draft { notes.left } else { 0 };
            let dated = notes.clone();
            view! {
                <h3 class="notes-name">{notes.version.name.clone()}</h3>
                {move || match released_on(&dated) {
                    Some(date) => view! { <p class="sprint-dates">{date}</p> }.into_any(),
                    None => draft.then(|| view! {
                        <p class="help">{move || t().versions.notes_draft}</p>
                    }).into_any(),
                }}
                {move || left_text(left, &t().versions).map(|text| view! { <p class="help">{text}</p> })}
                {notes.version.description.clone().map(|text| view! { <p class="version-about">{text}</p> })}
                {empty.then(|| view! { <p>{move || t().versions.notes_empty}</p> })}
                {notes.groups.into_iter().map(|group| {
                    let issue_type = group.issue_type;
                    view! {
                        <section class="notes-group">
                            <h4>{move || group_name(issue_type, t())}</h4>
                            <ul>
                                {group.issues.into_iter().map(|issue| view! {
                                    <li><b>{issue.key}</b>" · "{issue.title}</li>
                                }).collect_view()}
                            </ul>
                        </section>
                    }
                }).collect_view()}
            }
            .into_any()
        }
    }
    };
    move || {
        open.get().then(|| view! {
            <Modal title_id="notes-title" help_id="notes-help" close=Msg::ReleaseNotesClosed>
                <div class="notes-dialog">
                    <div class="dlg-head">
                        <div>
                            <h2 id="notes-title">{move || t().versions.notes_title}</h2>
                            <p id="notes-help">{move || store.project(|page| page.project().name.clone())}</p>
                        </div>
                        <CloseButton close=Msg::ReleaseNotesClosed/>
                    </div>
                    <div class="dlg-body notes">
                        {content}
                    </div>
                    <div class="dlg-foot">
                        {move || (copied() == Some(false)).then(|| view! {
                            <NoticeBox notice=move || t().versions.notes_not_copied dot="dot signal"/>
                        })}
                        <span class="sr-only" role="status">
                            {move || (copied() == Some(true)).then(|| t().versions.notes_copied)}
                        </span>
                        <button class="btn go" type="button" disabled=move || markdown().is_none()
                            on:click=move |_| if let Some(text) = markdown() {
                                store.send(Msg::CopyReleaseNotesPressed(text));
                            }>
                            {move || if copied() == Some(true) {
                                t().versions.notes_copied
                            } else {
                                t().versions.notes_copy
                            }}
                        </button>
                    </div>
                </div>
            </Modal>
        })
    }
}

#[cfg(test)]
mod tests {
    use ceiba_ui::gateway::{Version, VersionState};
    use ceiba_ui::language::Language;

    use super::{date_text, left_text};
    use crate::texts;

    #[test]
    fn a_draft_says_how_many_issues_are_left_out() {
        let texts = &texts::of(Language::Spanish).versions;
        assert_eq!(left_text(0, texts), None);
        assert_eq!(
            left_text(1, texts).as_deref(),
            Some("Falta 1 tarea por terminar; no sale en las notas.")
        );
        assert_eq!(
            left_text(3, texts).as_deref(),
            Some("Faltan 3 tareas por terminar; no salen en las notas.")
        );
    }

    #[test]
    fn a_row_says_when_it_was_released_or_is_expected() {
        let expected = Version {
            id: "1".to_owned(),
            name: "1.0".to_owned(),
            description: None,
            release_date: Some("2027-01-15".to_owned()),
            state: VersionState::Unreleased,
            released_at: None,
            revision: 1,
        };
        let released = Version {
            state: VersionState::Released,
            released_at: Some("2026-12-24T15:00:00Z".to_owned()),
            ..expected.clone()
        };
        let undated = Version {
            release_date: None,
            ..expected.clone()
        };
        // Stand in for the browser's formats, which need JavaScript.
        let says = |version: &Version, language| {
            date_text(
                version,
                &texts::of(language).versions,
                |date| format!("[{date}]"),
                |at| format!("<{at}>"),
            )
        };
        assert_eq!(
            says(&expected, Language::Spanish),
            "Prevista el [2027-01-15]"
        );
        assert_eq!(
            says(&released, Language::Spanish),
            "Publicada el <2026-12-24T15:00:00Z>"
        );
        assert_eq!(says(&undated, Language::Spanish), "Sin fecha prevista");
        assert_eq!(
            says(&expected, Language::English),
            "Expected on [2027-01-15]"
        );
    }
}
