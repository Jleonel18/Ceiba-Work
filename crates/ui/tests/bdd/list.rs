//! Steps of the tab «Lista»: searching (E8-1), saved filters (E8-2) and the
//! list view (E8-3).

use ceiba_ui::gateway::{Column, GatewayError, SavedFilter};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::list::{
    FilterFormError, FilterNotice, ListTab, QueryErrorKind, SearchNotice,
};
use ceiba_ui::screens::project::ProjectTab;
use ceiba_ui::{Msg, Route};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, account_of};
use crate::versions::page;

const KEY: &str = "PC";

fn list(world: &UiWorld) -> &ListTab {
    page(world).list()
}

fn row_keys(world: &UiWorld) -> Vec<String> {
    page(world)
        .list_rows()
        .iter()
        .map(|issue| issue.key.clone())
        .collect()
}

fn split(text: &str) -> Vec<String> {
    text.split(", ")
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

fn columns_of(text: &str) -> Vec<Column> {
    split(text)
        .iter()
        .map(|name| Column::parse(name).unwrap_or_else(|| panic!("no column {name:?}")))
        .collect()
}

fn stored(world: &UiWorld, name: &str) -> SavedFilter {
    world.server.with_project(KEY, |project| {
        project
            .filters
            .iter()
            .find(|filter| filter.name == name)
            .cloned()
            .unwrap_or_else(|| panic!("no filter {name:?}"))
    })
}

fn store_filter(
    world: &UiWorld,
    username: &str,
    name: &str,
    query: &str,
    columns: &str,
    shared: bool,
) {
    let id = world.server.new_id();
    let filter = SavedFilter {
        id,
        name: name.to_owned(),
        query: query.to_owned(),
        columns: columns_of(columns),
        shared,
        owner: account_of(username),
        revision: 1,
    };
    world
        .server
        .with_project(KEY, |project| project.filters.push(filter));
}

#[given(
    expr = "que el servidor responde a la consulta {string} con {string} y la escribe {string}"
)]
fn answers(world: &mut UiWorld, query: String, keys: String, written: String) {
    world
        .server
        .search_answers
        .borrow_mut()
        .insert(query, (split(&keys), written));
}

#[given("que el servidor tarda en responder las búsquedas")]
fn slow_searches(world: &mut UiWorld) {
    world.slow_searches = true;
}

#[when("llegan las respuestas")]
async fn answers_arrive(world: &mut UiWorld) {
    world.release().await;
}

#[when("las respuestas llegan en orden contrario")]
async fn answers_arrive_reversed(world: &mut UiWorld) {
    world.held_answers.make_contiguous().reverse();
    world.release().await;
}

#[given(
    expr = "que el servidor rechaza la siguiente búsqueda con {string} en la posición {int} por {string}"
)]
fn refuses_at(world: &mut UiWorld, code: String, position: u32, term: String) {
    let error = GatewayError::refused(422, code).at(Some(position), Some(term));
    world.server.fail_next(Call::Search, error);
}

#[given(expr = "que el servidor rechaza la siguiente búsqueda con {string} por {string}")]
fn refuses(world: &mut UiWorld, code: String, term: String) {
    let error = GatewayError::refused(422, code).at(None, Some(term));
    world.server.fail_next(Call::Search, error);
}

#[given("que el servidor no responde a la siguiente búsqueda")]
fn search_unreachable(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::Search, GatewayError::Unreachable);
}

#[given("que el servidor no responde a la siguiente lectura de los filtros")]
fn filters_unreachable(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::Filters, GatewayError::Unreachable);
}

#[given(expr = "que abre la pestaña «Lista» del proyecto {string}")]
#[when(expr = "abre la pestaña «Lista» del proyecto {string}")]
async fn opens_tab(world: &mut UiWorld, key: String) {
    world.go(Route::Projects).await;
    let id = world
        .server
        .with_project(&key, |project| project.id.clone());
    world.send(Msg::Navigate(Route::ProjectListView(id))).await;
}

#[when("recarga la página de la lista")]
async fn reloads(world: &mut UiWorld) {
    world.reload().await;
}

#[when("vuelve atrás a la lista")]
async fn goes_back(world: &mut UiWorld) {
    let id = page(world).project().id.clone();
    world.send(Msg::Navigate(Route::ProjectListView(id))).await;
}

#[then("la dirección es la de la lista del proyecto")]
fn address_is_list(world: &mut UiWorld) {
    let id = page(world).project().id.clone();
    assert_eq!(world.app().route(), &Route::ProjectListView(id));
}

#[then("está en la pestaña «Lista»")]
fn on_list(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::List);
}

#[given(expr = "que escribe la consulta {string}")]
#[when(expr = "escribe la consulta {string}")]
async fn types(world: &mut UiWorld, query: String) {
    world.send(Msg::QueryTyped(query)).await;
}

#[when("pulsa «Buscar»")]
async fn searches(world: &mut UiWorld) {
    world.send(Msg::QuerySubmitted).await;
}

#[when(expr = "elige el ejemplo {string}")]
async fn example(world: &mut UiWorld, query: String) {
    world.send(Msg::QueryExampleChosen(query)).await;
}

#[when("pulsa «Reintentar» en la lista")]
async fn retries(world: &mut UiWorld) {
    world.send(Msg::SearchRetryPressed).await;
}

#[then(expr = "la lista muestra las tareas {string}")]
fn shows(world: &mut UiWorld, keys: String) {
    assert_eq!(row_keys(world), split(&keys));
}

#[then(expr = "la lista cuenta {int} tareas")]
fn counts(world: &mut UiWorld, count: usize) {
    assert_eq!(list(world).result().map(<[_]>::len), Some(count));
}

#[then(expr = "la lista dibuja {int} filas")]
fn draws(world: &mut UiWorld, count: usize) {
    assert_eq!(page(world).list_rows().len(), count);
}

#[when("pulsa «Mostrar más»")]
async fn more(world: &mut UiWorld) {
    assert!(list(world).has_more());
    world.send(Msg::MoreRowsPressed).await;
}

#[then("no ofrece «Mostrar más»")]
fn no_more(world: &mut UiWorld) {
    assert!(!list(world).has_more());
}

#[given("solo se buscó la consulta vacía")]
#[then("solo se buscó la consulta vacía")]
fn only_empty(world: &mut UiWorld) {
    let requests = world.server.search_requests.borrow();
    assert!(!requests.is_empty());
    assert!(requests.iter().all(|(query, _)| query.is_empty()));
    assert_eq!(requests.len(), 1);
}

#[then(expr = "la consulta vacía se ha buscado {int} veces")]
fn searched_times(world: &mut UiWorld, times: usize) {
    let requests = world.server.search_requests.borrow();
    assert_eq!(
        requests
            .iter()
            .filter(|(query, _)| query.is_empty())
            .count(),
        times
    );
}

#[then(expr = "el campo de la consulta dice {string}")]
fn field(world: &mut UiWorld, query: String) {
    assert_eq!(list(world).query(), query);
}

fn query_error(world: &UiWorld) -> (QueryErrorKind, Option<String>, Option<u32>) {
    match list(world).notice() {
        Some(SearchNotice::Query(error)) => (
            error.kind(),
            error.term().map(str::to_owned),
            error.character(),
        ),
        other => panic!("expected a query error, got {other:?}"),
    }
}

#[then(expr = "la lista avisa de un campo que no existe, {string}, en el carácter {int}")]
fn unknown_field(world: &mut UiWorld, term: String, character: u32) {
    assert_eq!(
        query_error(world),
        (QueryErrorKind::UnknownField, Some(term), Some(character))
    );
}

#[then(expr = "la lista avisa de un nombre que no existe, {string}, sin carácter")]
fn unknown_value(world: &mut UiWorld, term: String) {
    assert_eq!(
        query_error(world),
        (QueryErrorKind::UnknownValue, Some(term), None)
    );
}

#[then("la lista avisa de que no hubo respuesta")]
fn unreachable(world: &mut UiWorld) {
    assert_eq!(list(world).notice(), Some(&SearchNotice::Unreachable));
}

#[then("la lista no tiene ningún aviso de la búsqueda")]
fn no_notice(world: &mut UiWorld) {
    assert_eq!(list(world).notice(), None);
}

// ---------- the columns (E8-3) ----------

#[then(expr = "las columnas de la lista son {string}")]
fn columns_are(world: &mut UiWorld, names: String) {
    assert_eq!(list(world).columns(), columns_of(&names));
}

#[when("abre la elección de columnas")]
async fn opens_columns(world: &mut UiWorld) {
    world.send(Msg::ColumnsPressed).await;
    assert!(list(world).is_choosing_columns());
}

#[when("cierra la elección de columnas")]
async fn closes_columns(world: &mut UiWorld) {
    world.send(Msg::ColumnsClosed).await;
    assert!(!list(world).is_choosing_columns());
}

#[when(expr = "quita la columna {string}")]
#[when(expr = "añade la columna {string}")]
async fn toggles(world: &mut UiWorld, name: String) {
    let column = Column::parse(&name).expect("a column");
    world.send(Msg::ColumnToggled(column)).await;
}

#[when(expr = "sube la columna {string}")]
async fn moves_up(world: &mut UiWorld, name: String) {
    let column = Column::parse(&name).expect("a column");
    world.send(Msg::ColumnMoved(column, false)).await;
}

#[given(expr = "que el proyecto {string} tiene {int} tareas más")]
fn many(world: &mut UiWorld, key: String, count: u32) {
    world.server.with_project(&key, |project| {
        let base = project.issues[0].clone();
        for _ in 0..count {
            let number = project.next_issue;
            project.next_issue += 1;
            let mut issue = base.clone();
            issue.id = ceiba_ui::gateway::IssueId(format!("issue-{key}-{number}"));
            issue.key = format!("{key}-{number}");
            issue.number = number;
            issue.rank = crate::support::rank_of_number(number);
            project.issues.push(issue);
        }
    });
}

#[when(expr = "abre la tarea {string} desde la lista")]
async fn opens_from_list(world: &mut UiWorld, key: String) {
    let id = page(world)
        .list_rows()
        .iter()
        .find(|issue| issue.key == key)
        .map(|issue| issue.id.clone())
        .expect("the row");
    world.send(Msg::IssueOpened(id)).await;
}

#[when(expr = "cambia el título de la tarea abierta a {string}")]
async fn retitles(world: &mut UiWorld, title: String) {
    world.send(Msg::IssueEditPressed).await;
    world.send(Msg::IssueTitleTyped(title)).await;
    world.send(Msg::IssueEditSubmitted).await;
}

#[when("elimina la tarea abierta")]
async fn deletes_open(world: &mut UiWorld) {
    world.send(Msg::IssueDeletePressed).await;
    world.send(Msg::IssueDeleteConfirmed).await;
}

#[then(expr = "la lista muestra el título {string} en la tarea {string}")]
fn title_is(world: &mut UiWorld, title: String, key: String) {
    let rows = page(world).list_rows();
    let row = rows.iter().find(|issue| issue.key == key).expect("the row");
    assert_eq!(row.title, title);
}

// ---------- saved filters (E8-2) ----------

#[given(
    expr = "que {string} guardó el filtro {string} con la consulta {string} y las columnas {string}"
)]
fn has_private(
    world: &mut UiWorld,
    username: String,
    name: String,
    query: String,
    columns: String,
) {
    store_filter(world, &username, &name, &query, &columns, false);
}

#[given(
    expr = "que {string} guardó el filtro compartido {string} con la consulta {string} y las columnas {string}"
)]
fn has_shared(world: &mut UiWorld, username: String, name: String, query: String, columns: String) {
    store_filter(world, &username, &name, &query, &columns, true);
}

#[given(expr = "que el filtro {string} cambió en el servidor")]
fn changed_by_other(world: &mut UiWorld, name: String) {
    world.server.with_project(KEY, |project| {
        let filter = project
            .filters
            .iter_mut()
            .find(|filter| filter.name == name)
            .expect("the filter");
        filter.revision += 1;
    });
}

#[given(expr = "que el filtro {string} se borró en el servidor")]
#[when(expr = "el filtro {string} se borra en el servidor")]
fn deleted_by_other(world: &mut UiWorld, name: String) {
    world.server.with_project(KEY, |project| {
        project.filters.retain(|filter| filter.name != name);
    });
}

#[when("se vuelven a leer los filtros")]
async fn reads_filters_again(world: &mut UiWorld) {
    world.send(Msg::RetryFiltersPressed).await;
}

#[when(expr = "guarda un filtro llamado {string}")]
async fn saves_new(world: &mut UiWorld, name: String) {
    world.send(Msg::NewFilterPressed).await;
    world.send(Msg::FilterNameTyped(name)).await;
    world.send(Msg::FilterFormSubmitted).await;
}

#[when("abre el diálogo de un filtro nuevo")]
async fn opens_new(world: &mut UiWorld) {
    world.send(Msg::NewFilterPressed).await;
}

#[when("abre el diálogo para cambiar el filtro")]
async fn opens_edit(world: &mut UiWorld) {
    world.send(Msg::EditFilterPressed).await;
}

#[when("marca compartir")]
async fn shares(world: &mut UiWorld) {
    world.send(Msg::FilterSharedToggled).await;
}

#[when(expr = "llama al filtro {string} y lo guarda")]
async fn names_and_saves(world: &mut UiWorld, name: String) {
    world.send(Msg::FilterNameTyped(name)).await;
    world.send(Msg::FilterFormSubmitted).await;
}

#[given(expr = "que elige el filtro {string}")]
#[when(expr = "elige el filtro {string}")]
async fn chooses(world: &mut UiWorld, name: String) {
    let id = stored(world, &name).id;
    world.send(Msg::SavedFilterChosen(id)).await;
}

#[when("guarda los cambios del filtro")]
async fn saves_changes(world: &mut UiWorld) {
    world.send(Msg::SaveFilterChangesPressed).await;
}

#[when("intenta guardar los cambios, renombrar y borrar el filtro")]
async fn tries_all(world: &mut UiWorld) {
    world.send(Msg::SaveFilterChangesPressed).await;
    world.send(Msg::EditFilterPressed).await;
    world.send(Msg::DeleteFilterPressed).await;
    world.send(Msg::DeleteFilterConfirmed).await;
}

#[when("pide borrar el filtro")]
async fn asks_delete(world: &mut UiWorld) {
    world.send(Msg::DeleteFilterPressed).await;
}

#[when("cancela el borrado")]
async fn cancels_delete(world: &mut UiWorld) {
    world.send(Msg::DeleteFilterCancelled).await;
}

#[when("confirma el borrado")]
async fn confirms_delete(world: &mut UiWorld) {
    world.send(Msg::DeleteFilterConfirmed).await;
}

#[then(expr = "se pide confirmar el borrado de {string}")]
fn confirming(world: &mut UiWorld, name: String) {
    let filter = list(world).removing().expect("a confirmation");
    assert_eq!(filter.name, name);
}

fn names_of(world: &UiWorld, mine: bool) -> Vec<String> {
    let me = world.app().session().expect("a session").account_id.clone();
    list(world)
        .filters()
        .loaded()
        .expect("the filters")
        .iter()
        .filter(|filter| (filter.owner == me) == mine)
        .map(|filter| filter.name.clone())
        .collect()
}

#[then(expr = "«Mis filtros» son {string}")]
fn mine(world: &mut UiWorld, names: String) {
    assert_eq!(names_of(world, true), split(&names));
}

#[then(expr = "los compartidos con el equipo son {string}")]
fn shared_ones(world: &mut UiWorld, names: String) {
    assert_eq!(names_of(world, false), split(&names));
}

fn sees_filter(world: &UiWorld, name: &str, username: &str, query: &str, shared: bool) {
    let filter = stored(world, name);
    assert_eq!(filter.owner, account_of(username));
    assert_eq!(filter.query, query);
    assert_eq!(filter.shared, shared);
}

#[then(expr = "el servidor tiene el filtro {string} de {string} con la consulta {string}, privado")]
fn has_stored_private(world: &mut UiWorld, name: String, username: String, query: String) {
    sees_filter(world, &name, &username, &query, false);
}

#[then(
    expr = "el servidor tiene el filtro {string} de {string} con la consulta {string}, compartido"
)]
fn has_stored_shared(world: &mut UiWorld, name: String, username: String, query: String) {
    sees_filter(world, &name, &username, &query, true);
}

#[then(expr = "el filtro elegido es {string}")]
fn chosen(world: &mut UiWorld, name: String) {
    assert_eq!(
        list(world).chosen().map(|filter| filter.name.as_str()),
        Some(name.as_str())
    );
}

#[then("el filtro elegido tiene cambios sin guardar")]
fn differs(world: &mut UiWorld) {
    assert!(list(world).differs_from_chosen());
}

#[then("el filtro elegido no tiene cambios sin guardar")]
fn same(world: &mut UiWorld) {
    assert!(list(world).chosen().is_some());
    assert!(!list(world).differs_from_chosen());
}

#[then("la lista avisa de que alguien cambió el filtro")]
fn filter_changed(world: &mut UiWorld) {
    assert_eq!(
        list(world).filter_notice(),
        Some(&FilterNotice::ChangedMeanwhile)
    );
}

#[then("la lista avisa de que el filtro ya no existe")]
fn filter_gone(world: &mut UiWorld) {
    assert_eq!(list(world).filter_notice(), Some(&FilterNotice::Gone));
}

#[then("no hay ningún diálogo de filtro abierto")]
fn no_dialog(world: &mut UiWorld) {
    assert_eq!(list(world).form(), None);
    assert_eq!(list(world).removing(), None);
}

#[then("el diálogo del filtro dice que falta el nombre")]
fn name_missing(world: &mut UiWorld) {
    let form = list(world).form().expect("the dialog");
    assert_eq!(form.error(), Some(&FilterFormError::NameMissing));
}

#[then("no se pudieron cargar los filtros")]
fn filters_failed(world: &mut UiWorld) {
    assert_eq!(list(world).filters(), &Loadable::Failed);
}

#[when("pulsa «Reintentar» en los filtros")]
async fn retries_filters(world: &mut UiWorld) {
    world.send(Msg::RetryFiltersPressed).await;
}
