//! The list of a project (E8-1 to E8-3): the query and its errors, the saved
//! filters and the table of the issues found, with the columns chosen. The
//! query is read by the system; nothing of it is read here. The selection
//! of its rows (E8-4) is in `bulk`.

use std::collections::HashSet;

use ceiba_ui::Msg;
use ceiba_ui::gateway::{AccountId, Column, IssueId, IssueType, SavedFilter};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::list::{
    FilterFormError, FilterNotice, QueryError, QueryErrorKind, SearchNotice,
};
use ceiba_ui::screens::project::ProjectPage;
use leptos::ev;
use leptos::prelude::*;

use super::board::{
    IssuePanelDialog, account_name, around, board_notice, bt, sprint_text, type_class, type_name,
    version_text,
};
use super::bulk::{BulkBar, BulkDialogs, BulkSaidBox, SelectDrawn, SelectRow};
use super::csv::{CsvButtons, CsvDialogs};
use super::dialogs::{CloseButton, Modal};
use super::{FailureNotice, NoticeBox, Spinner, focus, store};
use crate::texts::{self, ListTexts};
use crate::time;

fn lt() -> &'static ListTexts {
    &store().texts().list
}

fn column_name(column: Column) -> &'static str {
    lt().column_names[column as usize]
}

/// A row of the table: what each column says, in the order of `Column::ALL`.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    id: IssueId,
    key: String,
    title: String,
    issue_type: IssueType,
    cells: [String; 16],
}

fn rows_of(page: &ProjectPage) -> Vec<Row> {
    let text = bt();
    let language = store().with(|app| app.language());
    let board = page.board();
    let members = page.members().loaded();
    let person = |account: &Option<AccountId>| match (account, members) {
        (None, _) => String::new(),
        (Some(account), Some(members)) => account_name(members, account, text.unknown_account),
        (Some(_), None) => "…".to_owned(),
    };
    page.list_rows()
        .into_iter()
        .map(|issue| {
            let cells = Column::ALL.map(|column| match column {
                Column::Type => type_name(issue.issue_type).to_owned(),
                Column::Key => issue.key.clone(),
                Column::Title => issue.title.clone(),
                Column::Status => board
                    .column(&issue.status)
                    .map(|status| status.name.clone())
                    .unwrap_or_else(|| "…".to_owned()),
                Column::Assignee => person(&issue.assignee),
                Column::Reporter => person(&issue.reporter),
                Column::Priority => issue
                    .priority
                    .map(|priority| text.priorities[priority as usize].to_owned())
                    .unwrap_or_default(),
                Column::Points => issue
                    .points
                    .map(|points| points.to_string())
                    .unwrap_or_default(),
                Column::Labels => issue.labels.join(", "),
                Column::Sprint => board
                    .sprint_of(issue)
                    .and_then(|id| sprint_text(page.sprint_label(id), text))
                    .unwrap_or_default(),
                Column::Version => board
                    .version_of(issue)
                    .map(|id| version_text(page, id))
                    .unwrap_or_default(),
                Column::Parent => issue
                    .parent
                    .as_ref()
                    .map(|parent| {
                        board
                            .issue(parent)
                            .map_or_else(|| "…".to_owned(), |parent| parent.key.clone())
                    })
                    .unwrap_or_default(),
                Column::Start => issue
                    .start_date
                    .as_deref()
                    .map(|date| time::civil(date, language))
                    .unwrap_or_default(),
                Column::Due => issue
                    .due_date
                    .as_deref()
                    .map(|date| time::civil(date, language))
                    .unwrap_or_default(),
                Column::Created => issue
                    .created_at
                    .as_deref()
                    .map(|at| time::local(at, language, true))
                    .unwrap_or_default(),
                Column::Updated => issue
                    .updated_at
                    .as_deref()
                    .map(|at| time::local(at, language, true))
                    .unwrap_or_default(),
            });
            Row {
                id: issue.id.clone(),
                key: issue.key.clone(),
                title: issue.title.clone(),
                issue_type: issue.issue_type,
                cells,
            }
        })
        .collect()
}

#[component]
pub fn ListTabView() -> impl IntoView {
    let store = store();
    let panel = Memo::new(move |_| store.project(|page| page.board().panel().is_some()));
    view! {
        <div class="status" role="status">{board_notice}<ReadFailures/></div>
        <QueryForm/>
        <SearchSaid/>
        <Filters/>
        <Results/>
        <ColumnsDialog/>
        <CsvDialogs/>
        <FilterDialog/>
        <DeleteDialog/>
        {move || panel.get().then(|| view! { <IssuePanelDialog/> })}
    }
}

/// The issues or the sprints could not be read (D44).
#[component]
fn ReadFailures() -> impl IntoView {
    let store = store();
    let issues = Memo::new(move |_| store.project(|page| page.board().issues_failed()));
    let sprints = Memo::new(move |_| store.project(|page| page.sprints() == &Loadable::Failed));
    view! {
        {move || issues.get().then(|| view! {
            <div class="notice-row">
                <NoticeBox notice=move || bt().issues_failed dot="dot signal"/>
                <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryIssuesPressed)>
                    {move || bt().try_again}
                </button>
            </div>
        })}
        {move || sprints.get().then(|| view! {
            <div class="notice-row">
                <NoticeBox notice=move || store.texts().backlog.sprints_failed dot="dot signal"/>
                <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetrySprintsPressed)>
                    {move || bt().try_again}
                </button>
            </div>
        })}
    }
}

#[component]
fn QueryForm() -> impl IntoView {
    let store = store();
    let query = move || store.project(|page| page.list().query().to_owned());
    let searching = Memo::new(move |_| store.project(|page| page.list().is_searching()));
    let wrong =
        move || store.project(|page| matches!(page.list().notice(), Some(SearchNotice::Query(_))));
    view! {
        <form class="list-search" role="search" novalidate on:submit=move |ev: ev::SubmitEvent| {
            ev.prevent_default();
            store.send(Msg::QuerySubmitted);
        }>
            <label class="label" for="list-query">{move || lt().query}</label>
            <div class="list-search-row">
                <input id="list-query" class="input" type="text" autocomplete="off" spellcheck="false"
                    aria-invalid=move || wrong().to_string() aria-describedby="list-query-said"
                    prop:value=query
                    on:input=move |ev| store.send(Msg::QueryTyped(event_target_value(&ev)))/>
                <button class="btn go" type="submit">
                    {move || if searching.get() {
                        view! { <Spinner/>{move || lt().searching} }.into_any()
                    } else {
                        view! { {move || lt().search} }.into_any()
                    }}
                </button>
            </div>
        </form>
        <details class="list-help">
            <summary>{move || lt().help}</summary>
            <p>{move || lt().help_lead}</p>
            <ul>
                {(0..6).map(|index| view! {
                    <li>
                        <button class="list-example" type="button" on:click=move |_| {
                            store.send(Msg::QueryExampleChosen(lt().examples[index].to_owned()));
                        }>{move || lt().examples[index]}</button>
                    </li>
                }).collect_view()}
            </ul>
        </details>
    }
}

/// The sentence of what is wrong in a query, by its code.
fn query_sentence(error: &QueryError, text: &ListTexts) -> &'static str {
    match error.kind() {
        QueryErrorKind::TooLong => text.too_long,
        QueryErrorKind::Unexpected if error.term().is_none_or(str::is_empty) => text.unexpected_end,
        QueryErrorKind::Unexpected => text.unexpected_word,
        QueryErrorKind::UnclosedText => text.unclosed_text,
        QueryErrorKind::UnknownField => text.unknown_field,
        QueryErrorKind::UnknownFunction => text.unknown_function,
        QueryErrorKind::UnknownWord => text.unknown_word,
        QueryErrorKind::OperatorNotAllowed => text.operator_not_allowed,
        QueryErrorKind::InvalidValue => text.invalid_value,
        QueryErrorKind::TooComplex => text.too_complex,
        QueryErrorKind::UnknownValue => text.unknown_value,
    }
}

/// The sentence, the word and the character of a wrong query.
pub(super) fn query_said(error: &QueryError, text: &ListTexts) -> String {
    let mut said = query_sentence(error, text).to_owned();
    if let Some(term) = error.term().filter(|term| !term.is_empty()) {
        said.push(' ');
        said.push_str(&around(text.term, term));
    }
    if let Some(character) = error.character() {
        said.push(' ');
        said.push_str(&around(text.character, &character.to_string()));
    }
    said
}

/// Why the last search has no result of its own; the one before stays.
#[component]
fn SearchSaid() -> impl IntoView {
    let store = store();
    let notice = Memo::new(move |_| store.project(|page| page.list().notice().cloned()));
    view! {
        <div id="list-query-said" class="status" role="status">
            {move || notice.get().map(|notice| match notice {
                SearchNotice::Query(error) => view! {
                    <p class="err">{move || query_said(&error, lt())}</p>
                }.into_any(),
                SearchNotice::Unreachable => view! {
                    <div class="notice-row">
                        <NoticeBox notice=move || store.texts().failures.unreachable dot="dot signal"/>
                        <button class="btn second small" type="button" on:click=move |_| store.send(Msg::SearchRetryPressed)>
                            {move || store.texts().retry}
                        </button>
                    </div>
                }.into_any(),
                SearchNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
            })}
        </div>
    }
}

fn own_account() -> AccountId {
    store().with(|app| {
        app.session()
            .map(|session| session.account_id.clone())
            .unwrap_or_else(|| AccountId(String::new()))
    })
}

#[component]
fn Filters() -> impl IntoView {
    let store = store();
    let filters = Memo::new(move |_| store.project(|page| Some(page.list().filters().clone())));
    let chosen = Memo::new(move |_| {
        store.project(|page| page.list().chosen().map(|filter| filter.id.clone()))
    });
    let group = move |mine: bool| {
        let Some(Loadable::Loaded(all)) = filters.get() else {
            return ().into_any();
        };
        let account = own_account();
        let shown: Vec<SavedFilter> = all
            .into_iter()
            .filter(|filter| {
                if mine {
                    filter.owner == account
                } else {
                    filter.shared && filter.owner != account
                }
            })
            .collect();
        let empty = shown.is_empty().then(|| {
            view! { <p class="help">{move || if mine { lt().none_mine } else { lt().none_shared }}</p> }
        });
        view! {
            <ul class="list-filters">
                {shown.into_iter().map(|filter| {
                    let id = filter.id.clone();
                    let pressed = filter.id.clone();
                    let tag = mine && filter.shared;
                    view! {
                        <li>
                            <button class="list-filter" type="button"
                                aria-pressed=move || (chosen.get().as_deref() == Some(pressed.as_str())).to_string()
                                on:click=move |_| store.send(Msg::SavedFilterChosen(id.clone()))>
                                {filter.name.clone()}
                                {tag.then(|| view! { <span class="list-tag">{move || lt().shared_tag}</span> })}
                            </button>
                        </li>
                    }
                }).collect_view()}
            </ul>
            {empty}
        }
        .into_any()
    };
    let failed = move || filters.get() == Some(Loadable::Failed);
    let loaded = move || matches!(filters.get(), Some(Loadable::Loaded(_)));
    view! {
        <section class="list-saved" aria-labelledby="list-saved-title">
            <h2 id="list-saved-title">{move || lt().filters}</h2>
            <FilterSaid/>
            {move || failed().then(|| view! {
                <div class="notice-row">
                    <NoticeBox notice=move || lt().filters_failed dot="dot signal"/>
                    <button class="btn second small" type="button" on:click=move |_| store.send(Msg::RetryFiltersPressed)>
                        {move || store.texts().retry}
                    </button>
                </div>
            })}
            {move || loaded().then(|| view! {
                <div class="list-groups">
                    <div>
                        <h3 class="label">{move || lt().mine}</h3>
                        {move || group(true)}
                    </div>
                    <div>
                        <h3 class="label">{move || lt().shared_with_team}</h3>
                        {move || group(false)}
                    </div>
                </div>
                <FilterActions/>
            })}
        </section>
    }
}

/// What may be done with the filter chosen, and saving a new one.
#[component]
fn FilterActions() -> impl IntoView {
    let store = store();
    // Whether one is chosen, owned, changed and may be deleted.
    let state = Memo::new(move |_| {
        let account = own_account();
        store.project(|page| {
            let list = page.list();
            (
                list.chosen().is_some(),
                list.owns_chosen(&account),
                list.differs_from_chosen(),
                list.may_delete_chosen(&account, page.configures()),
            )
        })
    });
    let writing = move || store.project(|page| page.list().is_writing());
    let button = move |msg: Msg, label: fn(&ListTexts) -> &'static str| {
        view! {
            <button class="btn second small" type="button" disabled=writing
                on:click=move |_| store.send(msg.clone())>{move || label(lt())}</button>
        }
    };
    view! {
        <div class="actions">
            {move || {
                let (chosen, owned, differs, deletes) = state.get();
                view! {
                    {(owned && differs).then(|| button(Msg::SaveFilterChangesPressed, |t| t.save_changes))}
                    {button(Msg::NewFilterPressed, if chosen { |t| t.save_as } else { |t| t.save })}
                    {owned.then(|| button(Msg::EditFilterPressed, |t| t.rename))}
                    {deletes.then(|| button(Msg::DeleteFilterPressed, |t| t.delete))}
                }
            }}
        </div>
    }
}

#[component]
fn FilterSaid() -> impl IntoView {
    let store = store();
    let notice = Memo::new(move |_| store.project(|page| page.list().filter_notice().cloned()));
    view! {
        <div class="status" role="status">
            {move || notice.get().map(|notice| {
                let says = |words: fn(&ListTexts) -> texts::Notice| {
                    view! { <NoticeBox notice=move || words(lt()) dot="dot signal"/> }.into_any()
                };
                match notice {
                    FilterNotice::ChangedMeanwhile => says(|t| t.changed_meanwhile),
                    FilterNotice::Gone => says(|t| t.gone),
                    FilterNotice::TooMany => says(|t| t.too_many),
                    FilterNotice::Unreachable => says(|t| t.unreachable),
                    FilterNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
                }
            })}
        </div>
    }
}

#[component]
fn Results() -> impl IntoView {
    let store = store();
    let count =
        Memo::new(move |_| store.project(|page| page.list().result().map(<[IssueId]>::len)));
    // The issues of the page have been read at least once.
    let read = Memo::new(move |_| store.project(|page| page.board().has_issues_read()));
    let failed =
        Memo::new(move |_| store.project(|page| page.board().workflow() == &Loadable::Failed));
    let columns = Memo::new(move |_| store.project(|page| page.list().columns().to_vec()));
    let rows = Memo::new(move |_| store.project(rows_of));
    let ids = Memo::new(move |_| {
        rows.with(|rows| rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>())
    });
    let more = move || store.project(|page| page.list().has_more());
    // Whoever writes may select rows (E8-4).
    let selects = Memo::new(move |_| store.project(|page| page.writes()));
    let selected = Memo::new(move |_| store.project(|page| page.list().bulk().selected().clone()));
    let shown = Memo::new(move |_| (!failed.get() && read.get()).then(|| count.get()).flatten());
    let table = Memo::new(move |_| shown.get().is_some_and(|found| found > 0));
    // Nothing to wait for once a search or the issues failed: their notices
    // offer to try again.
    let waiting = Memo::new(move |_| {
        store.project(|page| {
            !page.board().issues_failed()
                && (page.list().is_searching()
                    || (!page.board().has_issues_read() && page.list().notice().is_none()))
        })
    });
    let loading = move || !failed.get() && shown.get().is_none() && waiting.get();
    view! {
        <div class="board-tools">
            <p class="list-count" role="status">
                {move || shown.get().map(|found| match found {
                    0 => lt().empty.to_owned(),
                    1 => lt().count_one.to_owned(),
                    found => around(lt().count, &found.to_string()),
                })}
            </p>
            <div class="list-tools">
                {move || (selects.get() && table.get() && more()).then(|| view! {
                    <button class="btn second small" type="button"
                        on:click=move |_| store.send(Msg::FoundSelectionPressed)>
                        {move || shown.get().map(|found| {
                            around(lt().bulk.select_found, &found.to_string())
                        })}
                    </button>
                })}
                <button class="btn second small" type="button" on:click=move |_| store.send(Msg::ColumnsPressed)>
                    {move || lt().columns}
                </button>
                <CsvButtons/>
            </div>
        </div>
        <BulkSaidBox/>
        <BulkBar/>
        <BulkDialogs/>
        {move || failed.get().then(|| view! {
            <div class="failed">
                <NoticeBox notice=move || bt().failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>{move || store.texts().retry}</button>
            </div>
        })}
        {move || loading().then(|| view! { <p class="loading" aria-busy="true">{move || lt().loading}</p> })}
        {move || table.get().then(|| view! {
            <div class="list-scroll" role="region" tabindex="0" aria-label=move || lt().table_label>
                <table class="list-table">
                    <thead>
                        <tr class="label">
                            {move || selects.get().then(|| view! {
                                <th scope="col" class="list-select">
                                    <SelectDrawn ids=ids selected=selected/>
                                </th>
                            })}
                            <For each=move || columns.get() key=|column| *column children=move |column| view! {
                                <th scope="col" data-column=column.as_str()>{move || column_name(column)}</th>
                            }/>
                        </tr>
                    </thead>
                    <tbody>
                        <For each=move || ids.get() key=|id| id.clone() children=move |id| view! {
                            <IssueRow id=id rows=rows columns=columns selects=selects selected=selected/>
                        }/>
                    </tbody>
                </table>
            </div>
        })}
        {move || (table.get() && more()).then(|| view! {
            <div class="actions list-more">
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::MoreRowsPressed)>
                    {move || lt().more}
                </button>
            </div>
        })}
    }
}

/// The column whose cell opens the issue: the title, or else the key, or
/// else the first one.
fn opener(columns: &[Column]) -> Option<Column> {
    [Column::Title, Column::Key]
        .into_iter()
        .find(|column| columns.contains(column))
        .or_else(|| columns.first().copied())
}

/// A row is drawn once per issue: a change redraws only the words in it, so
/// the button that opened the panel is still there when it closes.
#[component]
fn IssueRow(
    id: IssueId,
    rows: Memo<Vec<Row>>,
    columns: Memo<Vec<Column>>,
    selects: Memo<bool>,
    selected: Memo<HashSet<IssueId>>,
) -> impl IntoView {
    let store = store();
    let found = id.clone();
    let row =
        Memo::new(move |_| rows.with(|rows| rows.iter().find(|row| row.id == found).cloned()));
    let cells = move || {
        let opens = opener(&columns.get());
        columns
            .get()
            .into_iter()
            .map(|column| (column, opens == Some(column)))
            .collect::<Vec<_>>()
    };
    let opened_id = id.clone();
    let named = Signal::derive(move || {
        row.with(|row| {
            row.as_ref()
                .map(|row| format!("{} · {}", row.key, row.title))
                .unwrap_or_default()
        })
    });
    let chosen_id = id.clone();
    view! {
        <tr data-issue=id.0.clone()>
            {move || selects.get().then(|| view! {
                <td class="list-select">
                    <SelectRow id=chosen_id.clone() named=named selected=selected/>
                </td>
            })}
            <For each=cells key=|cell| *cell children=move |(column, opens)| {
                let text = move || {
                    row.with(|row| row.as_ref().map(|row| row.cells[column as usize].clone()))
                };
                let content = if opens {
                    let opened = opened_id.clone();
                    let label = move || {
                        row.with(|row| row.as_ref().map(|row| {
                            around(lt().open, &format!("{} · {}", row.key, row.title))
                        }))
                    };
                    view! {
                        <button class="list-open" type="button" aria-label=label
                            on:click=move |_| store.send(Msg::IssueOpened(opened.clone()))>{text}</button>
                    }
                    .into_any()
                } else if column == Column::Type {
                    let class = move || {
                        row.with(|row| row.as_ref().map(|row| type_class(row.issue_type)))
                    };
                    view! { <span class=class>{text}</span> }.into_any()
                } else {
                    view! { {text} }.into_any()
                };
                view! { <td data-column=column.as_str()>{content}</td> }
            }/>
        </tr>
    }
}

/// Which columns are shown, and in which order.
#[component]
fn ColumnsDialog() -> impl IntoView {
    let store = store();
    let open = Memo::new(move |_| store.project(|page| page.list().is_choosing_columns()));
    let choices = Memo::new(move |_| store.project(|page| page.list().column_choices()));
    let order = move || {
        choices
            .get()
            .into_iter()
            .map(|(column, _)| column)
            .collect::<Vec<_>>()
    };
    move || {
        open.get().then(|| view! {
            <Modal title_id="columns-title" help_id="columns-help" close=Msg::ColumnsClosed>
                <div class="create">
                    <div class="dlg-head">
                        <div>
                            <h2 id="columns-title">{move || lt().columns_title}</h2>
                            <p id="columns-help">{move || lt().columns_help}</p>
                        </div>
                        <CloseButton close=Msg::ColumnsClosed/>
                    </div>
                    <div class="dlg-body">
                        <ul class="list-columns">
                            <For each=order key=|column| *column children=move |column| view! {
                                <ColumnChoice column=column choices=choices/>
                            }/>
                        </ul>
                    </div>
                    <div class="dlg-foot">
                        <button class="btn go" type="button" on:click=move |_| store.send(Msg::ColumnsClosed)>
                            {move || lt().done}
                        </button>
                    </div>
                </div>
            </Modal>
        })
    }
}

#[component]
fn ColumnChoice(column: Column, choices: Memo<Vec<(Column, bool)>>) -> impl IntoView {
    let store = store();
    // Its place among those shown, and how many are.
    let place = Memo::new(move |_| {
        choices.with(|choices| {
            let shown = choices.iter().filter(|(_, shown)| *shown).count();
            let at = choices
                .iter()
                .position(|(known, shown)| *known == column && *shown);
            (at, shown)
        })
    });
    let move_button = move |down: bool| {
        let way = if down { "down" } else { "up" };
        let disabled = move || {
            let (at, shown) = place.get();
            at.is_none_or(|at| if down { at + 1 == shown } else { at == 0 })
        };
        let press = move |_| {
            store.send(Msg::ColumnMoved(column, down));
            // Moving the row drops the focus: it goes back to the button, or
            // to the other one at an end.
            request_animation_frame(move || {
                let item = format!(".list-columns [data-column={}]", column.as_str());
                let other = if down { "up" } else { "down" };
                focus(&format!("{item} [data-move={other}]:not(:disabled)"));
                focus(&format!("{item} [data-move={way}]:not(:disabled)"));
            });
        };
        view! {
            <button class="btn second small" type="button" data-move=way disabled=disabled
                aria-label=move || {
                    let words = if down { lt().move_down_of } else { lt().move_up_of };
                    around(words, column_name(column))
                }
                on:click=press>
                {move || if down { lt().move_down } else { lt().move_up }}
            </button>
        }
    };
    view! {
        <li data-column=column.as_str()>
            <label>
                <input type="checkbox"
                    prop:checked=move || place.get().0.is_some()
                    disabled=move || place.get().0.is_some() && place.get().1 == 1
                    on:change=move |_| store.send(Msg::ColumnToggled(column))/>
                {move || column_name(column)}
            </label>
            {move_button(false)}
            {move_button(true)}
        </li>
    }
}

fn form_error(error: FilterFormError) -> String {
    let text = lt();
    match error {
        FilterFormError::NameMissing => text.name_missing.to_owned(),
        FilterFormError::NameTooLong => text.name_too_long.to_owned(),
        FilterFormError::NameInvalidCharacter => text.name_invalid.to_owned(),
        FilterFormError::TooMany => {
            format!("{} {}", text.too_many.title, text.too_many.detail)
        }
        FilterFormError::ChangedMeanwhile => format!(
            "{} {}",
            text.changed_meanwhile.title, text.changed_meanwhile.detail
        ),
        FilterFormError::Query(error) => query_said(&error, text),
    }
}

/// Saving a filter, or renaming and sharing one.
#[component]
fn FilterDialog() -> impl IntoView {
    let store = store();
    let form = move || store.project(|page| page.list().form().cloned());
    let editing =
        Memo::new(move |_| store.project(|page| page.list().form().map(|form| form.is_editing())));
    let sending = move || store.project(|page| page.list().is_writing());
    let name = move || {
        form()
            .map(|form| form.name().to_owned())
            .unwrap_or_default()
    };
    let shared = move || form().is_some_and(|form| form.shared());
    // Offered to whoever writes issues, or to make a shared one private.
    let shares = Memo::new(move |_| {
        store.project(|page| page.writes() || page.list().form().is_some_and(|form| form.shared()))
    });
    let error = move || form().and_then(|form| form.error().cloned());
    move || {
        editing.get().map(|editing| view! {
            <Modal title_id="filter-title" help_id="filter-help" close=Msg::FilterFormClosed>
                <form class="create" novalidate on:submit=move |ev: ev::SubmitEvent| {
                    ev.prevent_default();
                    store.send(Msg::FilterFormSubmitted);
                }>
                    <div class="dlg-head">
                        <div>
                            <h2 id="filter-title">
                                {move || if editing { lt().rename_title } else { lt().save_title }}
                            </h2>
                            <p id="filter-help">{move || lt().save_help}</p>
                        </div>
                        <CloseButton close=Msg::FilterFormClosed/>
                    </div>
                    <div class="dlg-body">
                        <div class="field">
                            <label class="label" for="filter-name">{move || lt().name}</label>
                            <input id="filter-name" class="input" type="text" autocomplete="off" autofocus
                                readonly=sending
                                aria-invalid=move || error().is_some().to_string()
                                aria-describedby="filter-name-error" prop:value=name
                                on:input=move |ev| store.send(Msg::FilterNameTyped(event_target_value(&ev)))/>
                            <div id="filter-name-error" role="status">
                                {move || error().map(|error| view! { <p class="err">{form_error(error)}</p> })}
                            </div>
                        </div>
                        {move || shares.get().then(|| view! {
                            <label class="choice">
                                <input type="checkbox" prop:checked=shared disabled=sending
                                    on:change=move |_| store.send(Msg::FilterSharedToggled)/>
                                <span><b>{move || lt().share}</b>{move || lt().share_help}</span>
                            </label>
                        })}
                    </div>
                    <div class="dlg-foot">
                        <button class="btn second" type="button" disabled=sending
                            on:click=move |_| store.send(Msg::FilterFormClosed)>{move || store.texts().cancel}</button>
                        <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                            {move || if sending() {
                                view! { <Spinner/>{move || lt().saving} }.into_any()
                            } else {
                                view! { {move || lt().submit} }.into_any()
                            }}
                        </button>
                    </div>
                </form>
            </Modal>
        })
    }
}

#[component]
fn DeleteDialog() -> impl IntoView {
    let store = store();
    let name = Memo::new(move |_| {
        store.project(|page| page.list().removing().map(|filter| filter.name.clone()))
    });
    let sending = move || store.project(|page| page.list().is_writing());
    move || {
        name.get().map(|name| view! {
            <Modal title_id="filter-delete-title" help_id="filter-delete-help" close=Msg::DeleteFilterCancelled>
                <div class="create">
                    <div class="dlg-head">
                        <div>
                            <h2 id="filter-delete-title">{move || lt().delete_title}</h2>
                            <p id="filter-delete-help">{move || around(lt().delete_help, &name)}</p>
                        </div>
                        <CloseButton close=Msg::DeleteFilterCancelled/>
                    </div>
                    <div class="dlg-foot">
                        <button class="btn second" type="button" disabled=sending
                            on:click=move |_| store.send(Msg::DeleteFilterCancelled)>{move || store.texts().cancel}</button>
                        <button class="btn go" type="button" aria-disabled=move || sending().to_string()
                            on:click=move |_| store.send(Msg::DeleteFilterConfirmed)>
                            {move || if sending() {
                                view! { <Spinner/>{move || lt().deleting} }.into_any()
                            } else {
                                view! { {move || lt().delete_confirm} }.into_any()
                            }}
                        </button>
                    </div>
                </div>
            </Modal>
        })
    }
}
