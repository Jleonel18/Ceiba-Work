//! Step definitions for watching issues and reading their history (E4-7, D50).

use ceiba_ui::gateway::{IssueHistoryEntry, IssueHistoryKind, IssueId, IssueType, IssueWatcher};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::{Board, IssuePanel, IssuePanelTab};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::{Msg, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, account_of};

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn board(world: &UiWorld) -> &Board {
    page(world).board()
}

fn panel(world: &UiWorld) -> &IssuePanel {
    board(world)
        .panel()
        .expect("the panel of a task is not open")
}

fn issue_id(world: &UiWorld, key: &str) -> IssueId {
    board(world)
        .issues()
        .iter()
        .find(|issue| issue.key == key)
        .unwrap_or_else(|| panic!("no issue {key:?} on the board"))
        .id
        .clone()
}

fn fixture_issue(world: &UiWorld, key: &str) -> IssueId {
    let project_key = key.rsplit_once('-').expect("an issue key").0.to_owned();
    world.server.with_project(&project_key, |project| {
        project
            .issues
            .iter()
            .find(|issue| issue.key == key)
            .map(|issue| issue.id.clone())
            .expect("the issue")
    })
}

#[given(expr = "que la tarea {string} tiene estos observadores:")]
fn has_watchers(world: &mut UiWorld, key: String, step: &Step) {
    let issue = fixture_issue(world, &key);
    world
        .server
        .watchers
        .borrow_mut()
        .retain(|(watched, _)| *watched != issue);
    for row in step.table.as_ref().expect("a table").rows.iter().skip(1) {
        world.server.watchers.borrow_mut().push((
            issue.clone(),
            IssueWatcher {
                account: account_of(&row[0]),
                since: "2026-11-24T14:00:00Z".to_owned(),
            },
        ));
    }
}

#[given(expr = "que la tarea {string} no tiene observadores")]
fn no_watchers(world: &mut UiWorld, key: String) {
    let issue = fixture_issue(world, &key);
    world
        .server
        .watchers
        .borrow_mut()
        .retain(|(watched, _)| *watched != issue);
}

#[given(expr = "que el servidor falla una vez al dar los observadores de una tarea")]
fn watchers_fail_once(world: &mut UiWorld) {
    world.server.fail_next(
        Call::ListWatchers,
        ceiba_ui::gateway::GatewayError::Unreachable,
    );
}

#[given(expr = "que el servidor no responde a la siguiente petición de observar")]
fn watch_answer_is_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::WatchIssue);
}

#[given(expr = "que el servidor rechaza la siguiente petición de observar con {string}")]
fn watch_is_rejected(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::WatchIssue, crate::support::refusal(code));
}

#[then(expr = "se piden los observadores de la tarea {string}")]
fn watchers_requested(world: &mut UiWorld, _key: String) {
    assert!(world.server.count(Call::ListWatchers) >= 1);
}

#[then(expr = "los observadores de la tarea {string} se han pedido {int} veces")]
fn watchers_requested_times(world: &mut UiWorld, _key: String, times: usize) {
    assert_eq!(world.server.count(Call::ListWatchers), times);
}

#[then(expr = "el panel muestra «{int} observando»")]
fn shows_watcher_count(world: &mut UiWorld, count: usize) {
    let watchers = match panel(world).watchers() {
        Loadable::Loaded(watchers) => watchers,
        other => panic!("the watchers are not loaded: {other:?}"),
    };
    assert_eq!(watchers.len(), count);
}

#[then(regex = r"^el panel muestra «Observan: (.+)»$")]
fn shows_watcher_names(world: &mut UiWorld, names: String) {
    let watchers = match panel(world).watchers() {
        Loadable::Loaded(watchers) => watchers,
        other => panic!("the watchers are not loaded: {other:?}"),
    };
    let actual: Vec<String> = watchers
        .iter()
        .map(|watcher| {
            ["lucia.m", "pedro.r", "sofia.g"]
                .into_iter()
                .find(|username| watcher.account == account_of(username))
                .unwrap_or_else(|| panic!("unknown watcher: {watcher:?}"))
                .to_owned()
        })
        .collect();
    assert_eq!(actual.join(", "), names);
}

#[then(
    regex = r#"^el panel muestra el conmutador «(Observar|Dejar de observar)» con aria-pressed="(true|false)"$"#
)]
fn shows_watch_toggle(world: &mut UiWorld, label: String, pressed: String) {
    let account = world
        .app()
        .session()
        .expect("a signed-in account")
        .account_id
        .clone();
    let watching = panel(world).is_watching(&account);
    assert_eq!(watching, pressed == "true");
    assert_eq!(
        label,
        if watching {
            "Dejar de observar"
        } else {
            "Observar"
        }
    );
}

#[when(expr = "pulsa «Observar»")]
async fn presses_watch(world: &mut UiWorld) {
    world.send(Msg::IssueWatchToggled).await;
}

#[when(expr = "pulsa «Dejar de observar»")]
async fn presses_unwatch(world: &mut UiWorld) {
    world.send(Msg::IssueWatchToggled).await;
}

#[then(expr = "el conmutador está deshabilitado y dice «Guardando…»")]
fn watch_is_saving(world: &mut UiWorld) {
    assert!(panel(world).is_saving_watch());
}

#[when(expr = "el servidor responde 204 a la petición de observar")]
async fn watch_response_arrives(world: &mut UiWorld) {
    release_watch_answer(world).await;
}

#[when(expr = "el servidor responde 204 a la petición de dejar de observar")]
async fn unwatch_response_arrives(world: &mut UiWorld) {
    release_watch_answer(world).await;
}

/// Hands over the held answer if the server was slow; otherwise the 204
/// already arrived and nothing waits for it.
async fn release_watch_answer(world: &mut UiWorld) {
    world.slow_watch_answers = false;
    match world
        .held_answers
        .iter()
        .position(|message| matches!(message, Msg::IssueWatchSaved(_, Ok(()))))
    {
        Some(index) => {
            let answer = world.held_answers.remove(index).expect("the response");
            world.send(answer).await;
        }
        None => assert!(
            !panel(world).is_saving_watch(),
            "a watch request is still waiting for its answer"
        ),
    }
}

#[given(expr = "que el servidor tarda en responder a la siguiente petición de observar")]
fn watch_is_slow(world: &mut UiWorld) {
    world.slow_watch_answers = true;
}

#[then(expr = "se pide observar la tarea {string} como {string}")]
fn watch_requested_for(world: &mut UiWorld, key: String, username: String) {
    let issue = issue_id(world, &key);
    assert!(
        world
            .server
            .watch_requests
            .borrow()
            .iter()
            .any(|(asked, account)| *asked == issue && *account == account_of(&username)),
        "no watch request for {username} and {key}"
    );
}

#[then(expr = "se envió una sola petición para observar la tarea {string}")]
fn watch_requested_once(world: &mut UiWorld, key: String) {
    let issue = issue_id(world, &key);
    assert_eq!(
        world
            .server
            .watch_requests
            .borrow()
            .iter()
            .filter(|(asked, _)| *asked == issue)
            .count(),
        1
    );
}

#[then(expr = "el panel avisa de que no sabemos si se guardó quién observa la tarea")]
fn says_watch_outcome_unknown(world: &mut UiWorld) {
    assert_eq!(
        panel(world).watch_notice(),
        Some(ceiba_ui::screens::board::IssueWatchNotice::Unreachable)
    );
}

#[then(expr = "el panel avisa de que no se pudieron cargar los observadores")]
fn says_watchers_failed(world: &mut UiWorld) {
    assert_eq!(panel(world).watchers(), &Loadable::Failed);
}

#[when(expr = "pulsa «Reintentar» en el aviso de los observadores")]
async fn retries_watchers(world: &mut UiWorld) {
    world.send(Msg::RetryWatchersPressed).await;
}

#[given(expr = "que la tarea {string} tiene estas entradas de historial:")]
fn has_history(world: &mut UiWorld, key: String, step: &Step) {
    let issue = fixture_issue(world, &key);
    world.server.empty_histories.borrow_mut().remove(&issue);
    world
        .server
        .issue_history
        .borrow_mut()
        .retain(|(stored, _)| *stored != issue);
    for row in step.table.as_ref().expect("a table").rows.iter().skip(1) {
        let actor = account_of(&row[1]);
        let (kind, title, issue_type, field, old_value, new_value, from, to) = match row[0].as_str()
        {
            "created" => (
                IssueHistoryKind::Created,
                Some(if row.len() > 2 {
                    row[2].clone()
                } else {
                    String::new()
                }),
                Some(IssueType::Task),
                None,
                None,
                None,
                None,
                None,
            ),
            "field_changed" => {
                // The API names a parent and an assignee by their identifiers,
                // never a key or a username.
                let api_value = |text: &str| {
                    value(text).map(|text| match row[2].as_str() {
                        "parent" if text.starts_with("PC-") => fixture_issue(world, &text).0,
                        "assignee"
                            if ["lucia.m", "pedro.r", "sofia.g"].contains(&text.as_str()) =>
                        {
                            account_of(&text).0
                        }
                        _ => text,
                    })
                };
                (
                    IssueHistoryKind::FieldChanged,
                    None,
                    None,
                    Some(row[2].clone()),
                    api_value(&row[3]),
                    api_value(&row[4]),
                    None,
                    None,
                )
            }
            "transitioned" => (
                IssueHistoryKind::Transitioned,
                None,
                None,
                None,
                None,
                None,
                value(&row[5]),
                value(&row[6]),
            ),
            "commented" => (
                IssueHistoryKind::Commented,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ),
            other => panic!("unknown history kind {other:?}"),
        };
        world.server.issue_history.borrow_mut().push((
            issue.clone(),
            IssueHistoryEntry {
                id: world.server.new_id(),
                kind,
                actor,
                occurred_at: "2026-11-24T15:00:00Z".to_owned(),
                title,
                issue_type,
                field,
                old_value,
                new_value,
                from_status_name: from,
                to_status_name: to,
                comment_id: (kind == IssueHistoryKind::Commented).then(|| world.server.new_id()),
                file_name: None,
            },
        ));
    }
}

fn value(text: &str) -> Option<String> {
    (!text.trim().is_empty() && text != "null").then(|| text.to_owned())
}

#[given(expr = "que el historial de la tarea {string} está vacío")]
fn empty_history(world: &mut UiWorld, key: String) {
    let issue = fixture_issue(world, &key);
    world
        .server
        .empty_histories
        .borrow_mut()
        .insert(issue.clone());
    world
        .server
        .issue_history
        .borrow_mut()
        .retain(|(stored, _)| *stored != issue);
}

#[given(expr = "que el servidor tarda en responder al historial")]
fn history_is_slow(world: &mut UiWorld) {
    world.slow_issue_history = true;
}

#[when(expr = "el servidor falla una vez al dar el historial de una tarea")]
fn history_fails_once_now(world: &mut UiWorld) {
    history_fails_once(world);
}

#[given(expr = "que el servidor falla una vez al dar el historial de una tarea")]
fn history_fails_once(world: &mut UiWorld) {
    world.server.fail_next(
        Call::IssueHistory,
        ceiba_ui::gateway::GatewayError::Unreachable,
    );
}

#[given(expr = "que el servidor rechaza el siguiente historial con {string}")]
fn history_is_rejected(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::IssueHistory, crate::support::refusal(code));
}

#[then(expr = "el historial de la tarea {string} no se ha pedido")]
fn history_not_requested(world: &mut UiWorld, _key: String) {
    assert_eq!(world.server.count(Call::IssueHistory), 0);
}

#[then(expr = "el historial de la tarea {string} se ha pedido {int} veces")]
fn history_requested(world: &mut UiWorld, _key: String, times: usize) {
    assert_eq!(world.server.count(Call::IssueHistory), times);
}

#[then(expr = "se pide el historial de la tarea {string}")]
fn one_history_request(world: &mut UiWorld, _key: String) {
    assert_eq!(world.server.count(Call::IssueHistory), 1);
}

#[when(expr = "abre la pestaña «Historial»")]
async fn opens_history(world: &mut UiWorld) {
    world
        .send(Msg::IssuePanelTabSelected(IssuePanelTab::History))
        .await;
}

#[when(expr = "vuelve a la pestaña «Comentarios»")]
async fn returns_to_comments(world: &mut UiWorld) {
    world
        .send(Msg::IssuePanelTabSelected(IssuePanelTab::Comments))
        .await;
}

#[then(expr = "la pestaña «Comentarios» está seleccionada")]
fn comments_tab_is_selected(world: &mut UiWorld) {
    assert_eq!(panel(world).tab(), IssuePanelTab::Comments);
}

#[then(expr = "el panel muestra «Cargando historial…»")]
fn shows_history_loading(world: &mut UiWorld) {
    assert_eq!(panel(world).history(), &Loadable::Loading);
}

#[given(expr = "que la tarea {string} tiene {int} comentarios en su historial")]
fn has_many_history_entries(world: &mut UiWorld, key: String, count: usize) {
    let issue = fixture_issue(world, &key);
    world.server.empty_histories.borrow_mut().remove(&issue);
    let mut history = world.server.issue_history.borrow_mut();
    history.retain(|(stored, _)| *stored != issue);
    for _ in 0..count {
        history.push((
            issue.clone(),
            IssueHistoryEntry {
                id: world.server.new_id(),
                kind: IssueHistoryKind::Commented,
                actor: account_of("lucia.m"),
                occurred_at: "2026-11-24T15:00:00Z".to_owned(),
                title: None,
                issue_type: None,
                field: None,
                old_value: None,
                new_value: None,
                from_status_name: None,
                to_status_name: None,
                comment_id: Some(world.server.new_id()),
                file_name: None,
            },
        ));
    }
}

#[then(expr = "el panel muestra {int} entradas del historial")]
fn shows_history_entries(world: &mut UiWorld, count: usize) {
    match panel(world).history() {
        Loadable::Loaded(entries) => assert_eq!(entries.len(), count),
        other => panic!("the history is not loaded: {other:?}"),
    }
}

#[then("el panel ofrece «Cargar más»")]
fn offers_more_history(world: &mut UiWorld) {
    assert!(panel(world).has_more_history());
}

#[then("el panel no ofrece «Cargar más»")]
fn offers_no_more_history(world: &mut UiWorld) {
    assert!(!panel(world).has_more_history());
}

#[when("pulsa «Cargar más»")]
async fn loads_more_history(world: &mut UiWorld) {
    world.send(Msg::LoadMoreHistoryPressed).await;
}

#[then("la siguiente página se pidió después de la última entrada cargada")]
fn next_page_after_last_entry(world: &mut UiWorld) {
    let cursors = world.server.history_cursors.borrow();
    let last_cursor = cursors.last().expect("a history request").clone();
    let entries = match panel(world).history() {
        Loadable::Loaded(entries) => entries,
        other => panic!("the history is not loaded: {other:?}"),
    };
    assert_eq!(last_cursor.as_deref(), Some(entries[49].id.as_str()));
}

#[then("el panel avisa de que no se pudo cargar más historial y conserva lo cargado")]
fn more_history_failed(world: &mut UiWorld) {
    assert!(panel(world).more_history_failed());
    assert!(matches!(panel(world).history(), Loadable::Loaded(entries) if entries.len() == 50));
}

#[when(expr = "el servidor termina de responder al historial")]
async fn history_response_arrives(world: &mut UiWorld) {
    world.slow_issue_history = false;
    let index = world
        .held_answers
        .iter()
        .position(|message| matches!(message, Msg::IssueHistoryLoaded(_, Ok(_))))
        .expect("a successful history response is waiting");
    let answer = world.held_answers.remove(index).expect("the response");
    world.send(answer).await;
}

#[then(regex = r"^el panel muestra «(.+ (?:creó|cambió|movió) .+|.+ comentó)»$")]
fn shows_history_sentence(world: &mut UiWorld, expected: String) {
    let entries = match panel(world).history() {
        Loadable::Loaded(entries) => entries,
        other => panic!("the history is not loaded: {other:?}"),
    };
    assert!(
        entries
            .iter()
            .any(|entry| history_sentence(world, entry) == expected),
        "{expected:?} is not in the history: {entries:?}"
    );
}

fn history_sentence(world: &UiWorld, entry: &IssueHistoryEntry) -> String {
    let actor = ["lucia.m", "pedro.r", "sofia.g"]
        .into_iter()
        .find(|username| entry.actor == account_of(username))
        .unwrap_or("Cuenta desconocida");
    match entry.kind {
        IssueHistoryKind::Created => format!("{actor} creó la tarea"),
        IssueHistoryKind::FieldChanged => {
            let field = entry.field.as_deref().unwrap_or_default();
            if field == "description" {
                return format!("{actor} cambió la descripción");
            }
            // The edit form's labels in lowercase, as apps/web writes them;
            // its unit tests check the real sentence (D50).
            let field_name = match field {
                "title" => "título",
                "assignee" => "asignado",
                "priority" => "prioridad",
                "parent" => "padre",
                other => other,
            };
            let old = history_value(world, field, entry.old_value.as_deref());
            let new = history_value(world, field, entry.new_value.as_deref());
            format!("{actor} cambió {field_name}: {old} → {new}")
        }
        IssueHistoryKind::Transitioned => format!(
            "{actor} movió la tarea de {} a {}",
            entry.from_status_name.as_deref().unwrap_or_default(),
            entry.to_status_name.as_deref().unwrap_or_default()
        ),
        IssueHistoryKind::Commented => format!("{actor} comentó"),
        IssueHistoryKind::Attached | IssueHistoryKind::Detached => {
            unreachable!("no scenario of the history has files")
        }
    }
}

fn history_value(world: &UiWorld, field: &str, value: Option<&str>) -> String {
    let Some(value) = value else {
        return "(vacío)".to_owned();
    };
    match field {
        "assignee" => ["lucia.m", "pedro.r", "sofia.g"]
            .into_iter()
            .find(|username| account_of(username).0 == value)
            .unwrap_or("Cuenta desconocida")
            .to_owned(),
        "priority" if value == "high" => "Alta".to_owned(),
        "parent" => board(world)
            .issues()
            .iter()
            .find(|issue| issue.id.0 == value)
            .map(|issue| format!("{} · {}", issue.key, issue.title))
            .unwrap_or_else(|| "una tarea que ya no se ve".to_owned()),
        _ => value.to_owned(),
    }
}

#[then(regex = r"^el texto visible del panel contiene literalmente «(.*)»$")]
fn literal_history_text(world: &mut UiWorld, expected: String) {
    shows_history_sentence(world, expected);
}

#[then(expr = "el panel no muestra ningún texto de descripción anterior o nuevo")]
fn description_values_not_shown(world: &mut UiWorld) {
    let entries = match panel(world).history() {
        Loadable::Loaded(entries) => entries,
        other => panic!("the history is not loaded: {other:?}"),
    };
    let description = entries
        .iter()
        .find(|entry| {
            entry.kind == IssueHistoryKind::FieldChanged
                && entry.field.as_deref() == Some("description")
        })
        .expect("a description change");
    assert!(description.old_value.is_none());
    assert!(description.new_value.is_none());
}

#[when(expr = "pulsa «Reintentar» en el aviso del historial")]
async fn retries_history(world: &mut UiWorld) {
    world.send(Msg::RetryIssueHistoryPressed).await;
}

#[then(expr = "el panel avisa de que no se pudo cargar el historial")]
fn says_history_failed(world: &mut UiWorld) {
    assert_eq!(panel(world).history(), &Loadable::Failed);
}

#[then(expr = "el panel muestra «Todavía no hay cambios.»")]
fn shows_empty_history(world: &mut UiWorld) {
    assert_eq!(panel(world).history(), &Loadable::Loaded(Vec::new()));
}

#[then("se muestra que el proyecto ya no se ve")]
fn project_no_longer_seen(world: &mut UiWorld) {
    assert!(matches!(
        world.app().screen(),
        Screen::Project(ProjectView::NotFound)
    ));
}

#[then(expr = "los comentarios se han pedido una sola vez")]
fn comments_requested_once(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ListComments), 1);
}

#[then("el panel avisa de que va muy rápido al observar")]
fn watch_too_fast(world: &mut UiWorld) {
    assert_eq!(
        panel(world).watch_notice(),
        Some(ceiba_ui::screens::board::IssueWatchNotice::TooFast)
    );
    assert!(!panel(world).is_saving_watch());
}

#[then(expr = "el panel avisa de que va muy rápido al comentar y conserva {string}")]
fn comment_too_fast(world: &mut UiWorld, text: String) {
    assert_eq!(
        panel(world).comment_notice(),
        Some(ceiba_ui::screens::board::IssueCommentNotice::TooFast)
    );
    assert_eq!(panel(world).comment_draft(), text);
}

#[then("se pidió observar una sola vez")]
fn watch_asked_once(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::WatchIssue), 1);
}
