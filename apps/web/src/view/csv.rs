//! Exporting and importing CSV from the list (E8-5): their two buttons and
//! dialogs. What each step offers is decided by `ceiba-ui`; everything that
//! comes from the file is drawn as text.

use ceiba_ui::Msg;
use ceiba_ui::gateway::{FileContent, MAX_IMPORT_BYTES, Separator};
use ceiba_ui::screens::csv::{
    ExportError, ImportDialog, ImportError, ImportOutcome, ImportStep, RowReason, RowSaid,
};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use super::board::{around, bt, edit_error_text};
use super::dialogs::{CloseButton, Modal};
use super::{FailureNotice, NoticeBox, Spinner, focus, store};
use crate::texts::CsvTexts;

fn text() -> &'static CsvTexts {
    &store().texts().list.csv
}

/// «Exportar» and «Importar», each for whoever may.
#[component]
pub fn CsvButtons() -> impl IntoView {
    let store = store();
    // There is a query on screen to export once the first answer arrived.
    let exports = Memo::new(move |_| {
        store.project(|page| page.exports_data() && page.list().result().is_some())
    });
    let imports = Memo::new(move |_| store.project(|page| page.imports_data()));
    view! {
        {move || exports.get().then(|| view! {
            <button class="btn second small" type="button" on:click=move |_| store.send(Msg::ExportPressed)>
                {move || text().export}
            </button>
        })}
        {move || imports.get().then(|| view! {
            <button class="btn second small" type="button" on:click=move |_| store.send(Msg::ImportPressed)>
                {move || text().import}
            </button>
        })}
    }
}

#[component]
pub fn CsvDialogs() -> impl IntoView {
    let store = store();
    let exporting = Memo::new(move |_| store.project(|page| page.list().csv().export().is_some()));
    let importing = Memo::new(move |_| store.project(|page| page.list().csv().import().is_some()));
    view! {
        {move || exporting.get().then(|| view! { <ExportDialogView/> })}
        {move || importing.get().then(|| view! { <ImportDialogView/> })}
    }
}

// ---------- exporting ----------

#[component]
fn ExportDialogView() -> impl IntoView {
    let store = store();
    let count =
        Memo::new(move |_| store.project(|page| page.list().result().map_or(0, <[_]>::len)));
    let chosen = Memo::new(move |_| {
        let language = store.with(|app| app.language());
        store.project(|page| Some(page.list().csv().separator(language)))
    });
    let sending = move || {
        store.project(|page| {
            page.list()
                .csv()
                .export()
                .is_some_and(|dialog| dialog.is_sending())
        })
    };
    let error = Memo::new(move |_| {
        store.project(|page| {
            page.list()
                .csv()
                .export()
                .and_then(|dialog| dialog.error().cloned())
        })
    });
    let option = move |separator: Separator, label: fn() -> &'static str| {
        view! {
            <label class="choice">
                <input type="radio" name="separator" autofocus=move || chosen.get() == Some(separator)
                    prop:checked=move || chosen.get() == Some(separator)
                    on:change=move |_| store.send(Msg::ExportSeparatorChosen(separator))/>
                <span><b>{label}</b></span>
            </label>
        }
    };
    view! {
        <Modal title_id="export-title" help_id="export-help" close=Msg::ExportClosed>
            <form class="create" novalidate on:submit=move |ev: ev::SubmitEvent| {
                ev.prevent_default();
                store.send(Msg::ExportConfirmed);
            }>
                <div class="dlg-head">
                    <div>
                        <h2 id="export-title">{move || text().export_title}</h2>
                        <p id="export-help">
                            {move || match count.get() {
                                1 => text().export_one.to_owned(),
                                count => around(text().export_many, &count.to_string()),
                            }}
                        </p>
                    </div>
                    <CloseButton close=Msg::ExportClosed/>
                </div>
                <div class="dlg-body">
                    <fieldset class="field" disabled=sending>
                        <legend class="label">{move || text().separator}</legend>
                        <div class="choices">
                            {option(Separator::Comma, || text().comma)}
                            {option(Separator::Semicolon, || text().semicolon)}
                        </div>
                    </fieldset>
                    <div role="status">{move || error.get().map(export_error)}</div>
                </div>
                <div class="dlg-foot">
                    <button class="btn second" type="button" disabled=sending
                        on:click=move |_| store.send(Msg::ExportClosed)>{move || store.texts().cancel}</button>
                    <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                        {move || if sending() {
                            view! { <Spinner/>{move || text().exporting} }.into_any()
                        } else {
                            view! { {move || text().download} }.into_any()
                        }}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

fn export_error(error: ExportError) -> AnyView {
    match error {
        ExportError::TooFast => view! {
            <NoticeBox notice=move || bt().too_fast dot="dot signal"/>
        }
        .into_any(),
        ExportError::Query(wrong) => view! {
            <p class="err">
                <i class="dot sm signal"></i>
                {move || super::list::query_said(&wrong, &store().texts().list)}
            </p>
        }
        .into_any(),
        ExportError::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
    }
}

// ---------- importing ----------

/// Reads the dialog of the import, tracking it.
fn import<R: Default>(read: impl FnOnce(&ImportDialog) -> R) -> R {
    store().project(|page| page.list().csv().import().map(read).unwrap_or_default())
}

#[component]
fn ImportDialogView() -> impl IntoView {
    let store = store();
    let step = Memo::new(move |_| {
        store.project(|page| page.list().csv().import().map(ImportDialog::step))
    });
    // Each step takes the focus: what had it is gone.
    Effect::new(move |was: Option<Option<ImportStep>>| {
        let now = step.get();
        if was.is_some_and(|was| was != now) {
            request_animation_frame(move || {
                focus(match now {
                    Some(ImportStep::Choose) => "#import-file",
                    Some(ImportStep::Review) => "#import-said",
                    _ => "#import-result",
                });
            });
        }
        now
    });
    let sending = move || import(ImportDialog::is_sending);
    view! {
        <Modal title_id="import-title" help_id="import-help" close=Msg::ImportClosed>
            <div class="create">
                <div class="dlg-head">
                    <div>
                        <h2 id="import-title">{move || text().import_title}</h2>
                        <p id="import-help">{move || text().import_help}</p>
                    </div>
                    <CloseButton close=Msg::ImportClosed/>
                </div>
                {move || match step.get() {
                    Some(ImportStep::Choose) => view! { <ChooseStep/> }.into_any(),
                    Some(ImportStep::Review) => view! { <ReviewStep/> }.into_any(),
                    Some(ImportStep::Result) => view! { <ResultStep/> }.into_any(),
                    None => ().into_any(),
                }}
                <div class="dlg-foot">
                    <button class="btn second" type="button" disabled=sending
                        on:click=move |_| store.send(Msg::ImportClosed)>
                        {move || if step.get() == Some(ImportStep::Result) {
                            text().close
                        } else {
                            store.texts().cancel
                        }}
                    </button>
                    {move || (step.get() == Some(ImportStep::Review)).then(|| view! { <CreateButton/> })}
                </div>
            </div>
        </Modal>
    }
}

fn error_sentence(error: ImportError) -> AnyView {
    let words: fn(&CsvTexts) -> &'static str = match error {
        ImportError::TooFast => {
            return view! { <NoticeBox notice=move || bt().too_fast dot="dot signal"/> }.into_any();
        }
        ImportError::Failed(failure) => {
            return view! { <FailureNotice failure=failure/> }.into_any();
        }
        ImportError::TooLarge => |text| text.too_large,
        ImportError::Unreadable => |text| text.unreadable,
        ImportError::Empty => |text| text.empty,
        ImportError::NotCsv => |text| text.not_csv,
        ImportError::NoTitleColumn => |text| text.no_title_column,
        ImportError::TooManyRows => |text| text.too_many_rows,
    };
    view! { <p class="err"><i class="dot sm signal"></i>{move || words(text())}</p> }.into_any()
}

#[component]
fn ImportSaid() -> impl IntoView {
    let error = Memo::new(move |_| import(ImportDialog::error));
    view! { <div role="status">{move || error.get().map(error_sentence)}</div> }
}

/// Reads the chosen file and hands it over. One that does not fit is not even
/// read.
fn chosen(ev: &ev::Event) {
    let store = store();
    let Some(input) = ev
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    let file = input.files().and_then(|files| files.get(0));
    // The same file can be chosen again.
    input.set_value("");
    let Some(file) = file else {
        return;
    };
    if file.size() > MAX_IMPORT_BYTES as f64 {
        store.send(Msg::ImportFileRefused(ImportError::TooLarge));
        return;
    }
    spawn_local(async move {
        store.send(match JsFuture::from(file.array_buffer()).await {
            Ok(content) => {
                let content = js_sys::Uint8Array::new(&content).to_vec();
                Msg::ImportFileChosen(file.name(), FileContent::new(&content))
            }
            Err(_) => Msg::ImportFileRefused(ImportError::Unreadable),
        });
    });
}

#[component]
fn ChooseStep() -> impl IntoView {
    view! {
        <div class="dlg-body">
            <div class="field">
                <label class="label" for="import-file">{move || text().file}</label>
                <input id="import-file" type="file" accept=".csv,text/csv" autofocus
                    aria-describedby="import-help" on:change=move |ev| chosen(&ev)/>
            </div>
            <ImportSaid/>
        </div>
    }
}

/// A list of names from the file, under what happens with them.
fn names(title: fn(&CsvTexts) -> &'static str, names: Vec<String>) -> Option<impl IntoView> {
    (!names.is_empty()).then(|| {
        view! {
            <div>
                <p><b>{move || title(text())}</b></p>
                <ul class="csv-list">
                    {names.into_iter().map(|name| view! { <li>{name}</li> }).collect_view()}
                </ul>
            </div>
        }
    })
}

fn reason_text(reason: RowReason) -> &'static str {
    use ceiba_ui::screens::board::IssueEditError as Edit;
    match reason {
        // Those of the form of an issue ask the person to type.
        RowReason::Edit(Edit::TitleMissing) => text().title_missing,
        RowReason::Edit(Edit::PointsInvalid) => text().invalid_points,
        RowReason::Edit(Edit::InvalidDate) => text().invalid_date,
        RowReason::Edit(Edit::ParentMissing) => text().parent_missing,
        RowReason::Edit(error) => edit_error_text(error),
        RowReason::DescriptionTooLong => text().description_too_long,
        RowReason::InvalidCharacter => text().invalid_character,
        RowReason::InvalidLabels => text().invalid_labels,
        RowReason::ParentNotFound => text().parent_not_found,
        RowReason::ParentNotAllowed => text().parent_not_allowed,
        RowReason::ParentCycle => text().parent_cycle,
        RowReason::ParentFailed => text().parent_failed,
        RowReason::InvalidStatus => text().invalid_status,
        RowReason::NotAllowed => text().not_allowed,
        RowReason::ChangedMeanwhile => bt().edit_changed_meanwhile.title,
        RowReason::Other => text().row_other,
    }
}

fn row_list(title: fn(&CsvTexts) -> &'static str, rows: Vec<RowSaid>) -> Option<impl IntoView> {
    (!rows.is_empty()).then(|| {
        view! {
            <div>
                <p><b>{move || title(text())}</b></p>
                <ul class="csv-list">
                    {rows.into_iter().map(|said| view! {
                        <li>
                            {move || around(text().row, &said.row.to_string())}
                            {move || reason_text(said.reason)}
                        </li>
                    }).collect_view()}
                </ul>
            </div>
        }
    })
}

#[component]
fn ReviewStep() -> impl IntoView {
    let store = store();
    let name = Memo::new(move |_| import(|dialog| dialog.file_name().map(str::to_owned)));
    let looking = move || import(ImportDialog::is_looking);
    let sending = move || import(ImportDialog::is_sending);
    let preview = Memo::new(move |_| import(|dialog| dialog.preview().cloned()));
    let problems = Memo::new(move |_| import(ImportDialog::problems));
    // Drawn once, so it keeps the focus while the file is looked at again.
    let offered = Memo::new(move |_| import(|dialog| dialog.statuses_offered().is_some()));
    let ticked = move || import(ImportDialog::statuses_offered) == Some(true);
    let again = Memo::new(move |_| import(ImportDialog::can_look_again));
    view! {
        <div class="dlg-body">
            <div id="import-said" class="status" role="status" tabindex="-1">
                <p class="csv-name">{move || name.get()}</p>
                {move || looking().then(|| view! { <p class="loading">{move || text().looking}</p> })}
                {move || preview.get().map(|preview| view! {
                    <p><b>{move || if preview.ready == 1 && preview.rows == 1 {
                        text().ready_one.to_owned()
                    } else {
                        let (before, between, after) = text().ready;
                        format!("{before}{}{between}{}{after}", preview.ready, preview.rows)
                    }}</b></p>
                })}
            </div>
            <div class="csv-box" role="group" tabindex="0" aria-label=move || text().details>
                {move || preview.get().map(|preview| view! {
                    {names(|text| text.ignored, preview.ignored_columns)}
                    {names(|text| text.people, preview.unknown_people)}
                    {names(|text| text.sprints, preview.unknown_sprints)}
                    {names(|text| text.versions, preview.unknown_versions)}
                    {names(|text| text.statuses, preview.missing_statuses)}
                })}
                {move || row_list(|text| text.problems, problems.get())}
            </div>
            {move || offered.get().then(|| view! {
                <label class="choice">
                    <input type="checkbox" prop:checked=ticked disabled=sending
                        on:change=move |_| store.send(Msg::ImportStatusesToggled)/>
                    <span><b>{move || text().create_statuses}</b></span>
                </label>
            })}
            {move || {
                let starts_first = !ticked()
                    && preview.with(|preview| {
                        preview.as_ref().is_some_and(|preview| !preview.missing_statuses.is_empty())
                    });
                starts_first.then(|| view! { <p class="help">{move || text().first_status}</p> })
            }}
            <ImportSaid/>
            <div class="actions">
                <button class="btn second small" type="button" disabled=sending
                    on:click=move |_| store.send(Msg::ImportAnotherPressed)>{move || text().another}</button>
                {move || again.get().then(|| view! {
                    <button class="btn second small" type="button"
                        on:click=move |_| store.send(Msg::ImportLookRetried)>{move || text().look_again}</button>
                })}
            </div>
        </div>
    }
}

#[component]
fn CreateButton() -> impl IntoView {
    let store = store();
    let ready = Memo::new(move |_| import(|dialog| dialog.preview().map(|preview| preview.ready)));
    let sending = move || import(ImportDialog::is_sending);
    let idle = move || !import(ImportDialog::can_import) && !sending();
    view! {
        <button class="btn go" class:idle=idle type="button"
            aria-disabled=move || (idle() || sending()).to_string()
            on:click=move |_| store.send(Msg::ImportConfirmed)>
            {move || if sending() {
                view! { <Spinner/>{move || text().creating} }.into_any()
            } else {
                view! {
                    {move || match ready.get() {
                        None => text().create_none.to_owned(),
                        Some(1) => text().create_one.to_owned(),
                        Some(ready) => around(text().create_many, &ready.to_string()),
                    }}
                }.into_any()
            }}
        </button>
    }
}

#[component]
fn ResultStep() -> impl IntoView {
    let outcome = Memo::new(move |_| import(|dialog| dialog.outcome().cloned()));
    view! {
        <div class="dlg-body">
            <div id="import-result" class="csv-box" role="status" tabindex="0">
                {move || outcome.get().map(|outcome| match outcome {
                    ImportOutcome::Done { created, refused, partial } => view! {
                        <p><b>{move || match created {
                            1 => text().created_one.to_owned(),
                            created => around(text().created, &created.to_string()),
                        }}</b></p>
                        {row_list(|text| text.refused, refused)}
                        {row_list(|text| text.partial, partial)}
                    }.into_any(),
                    ImportOutcome::Unsure(failure) => view! {
                        <NoticeBox notice=move || text().unsure dot="dot signal"/>
                        <FailureNotice failure=failure/>
                    }.into_any(),
                })}
            </div>
        </div>
    }
}
