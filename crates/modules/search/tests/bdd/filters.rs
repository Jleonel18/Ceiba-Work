//! Steps of the scenarios about the saved filters of a project.

use ceiba_search::application::ports::{SavedFilterRepository, SearchAction};
use ceiba_search::application::{
    DeleteFilter, EditFilter, FilterDraft, FilterError, ListFilters, SaveFilter, SearchIssues,
    SearchIssuesError,
};
use ceiba_search::domain::{
    Columns, FilterEvent, FilterViolation, Language, MAX_FILTERS_PER_OWNER, SavedFilter,
};
use ceiba_search::testing::SilentFilterEvents;
use cucumber::{given, then, when};

use crate::support::SearchWorld;

fn draft(name: &str, query: &str, shared: bool) -> FilterDraft {
    FilterDraft {
        name: name.to_owned(),
        query: query.to_owned(),
        columns: None,
        shared,
    }
}

async fn save(world: &mut SearchWorld, username: &str, draft: FilterDraft) {
    let actor = world.account(username);
    let saved = SaveFilter::new(
        &world.filters,
        &world.access,
        &SilentFilterEvents,
        &world.clock,
        &world.ids,
    )
    .execute(actor, world.organization, world.project, draft)
    .await;
    world.asked = Some(saved.as_ref().map(|_| ()).map_err(Clone::clone));
    if let Ok(filter) = saved {
        world
            .filter_ids
            .insert(filter.name().as_str().to_owned(), filter.id());
        world.saved = Some(filter);
    }
}

async fn stored(world: &SearchWorld, name: &str) -> SavedFilter {
    let id = world.filter_ids[name];
    world.filters.find(id).await.unwrap().unwrap()
}

async fn edit(
    world: &mut SearchWorld,
    username: &str,
    filter: &str,
    revision: u64,
    draft: FilterDraft,
) {
    let actor = world.account(username);
    let id = world.filter_ids[filter];
    let edited = EditFilter::new(
        &world.filters,
        &world.access,
        &SilentFilterEvents,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        world.organization,
        world.project,
        id,
        revision,
        draft,
    )
    .await;
    world.asked = Some(edited.as_ref().map(|_| ()).map_err(Clone::clone));
    if let Ok(filter) = edited {
        world
            .filter_ids
            .insert(filter.name().as_str().to_owned(), filter.id());
        world.saved = Some(filter);
    }
}

/// An edit of only the name, keeping the query and the sharing it has.
async fn rename(world: &mut SearchWorld, username: &str, from: &str, to: &str, revision: u64) {
    let filter = stored(world, from).await;
    let draft = draft(
        to,
        &filter.query().written(Language::English),
        filter.is_shared(),
    );
    edit(world, username, from, revision, draft).await;
}

async fn listed(world: &mut SearchWorld, username: &str) -> Result<Vec<SavedFilter>, FilterError> {
    let actor = world.account(username);
    ListFilters::new(&world.filters, &world.access)
        .execute(actor, world.organization, world.project)
        .await
}

fn done(world: &SearchWorld) {
    assert_eq!(world.asked, Some(Ok(())));
}

#[given(expr = "que {string} es administradora del proyecto")]
fn admin(world: &mut SearchWorld, name: String) {
    let account = world.account(&name);
    world.access.grant(
        account,
        world.organization,
        world.project,
        &[
            SearchAction::View,
            SearchAction::Share,
            SearchAction::ManageShared,
        ],
    );
}

#[given(expr = "que {string} dejó el proyecto")]
fn leaves(world: &mut SearchWorld, name: String) {
    let account = world.account(&name);
    world
        .access
        .revoke(account, world.organization, world.project);
}

#[when(regex = r#"^"([^"]+)" guarda el filtro( compartido)? "([^"]*)" con la búsqueda «(.*)»$"#)]
async fn saves(
    world: &mut SearchWorld,
    username: String,
    shared: String,
    name: String,
    query: String,
) {
    let draft = draft(&name, &query, !shared.is_empty());
    save(world, &username, draft).await;
}

#[given(
    regex = r#"^que "([^"]+)" guardó el filtro( compartido)? "([^"]*)" con la búsqueda «(.*)»$"#
)]
async fn has_saved(
    world: &mut SearchWorld,
    username: String,
    shared: String,
    name: String,
    query: String,
) {
    saves(world, username, shared, name, query).await;
    done(world);
}

fn with_columns(name: &str, columns: &str) -> FilterDraft {
    let columns = columns
        .split(',')
        .map(str::trim)
        .filter(|column| !column.is_empty())
        .map(str::to_owned)
        .collect();
    FilterDraft {
        columns: Some(columns),
        ..draft(name, "", false)
    }
}

#[when(regex = r#"^"([^"]+)" guarda el filtro "([^"]*)" con las columnas "(.*)"$"#)]
async fn saves_columns(world: &mut SearchWorld, username: String, name: String, columns: String) {
    save(world, &username, with_columns(&name, &columns)).await;
}

#[given(regex = r#"^que "([^"]+)" guardó el filtro "([^"]*)" con las columnas "(.*)"$"#)]
async fn has_saved_columns(
    world: &mut SearchWorld,
    username: String,
    name: String,
    columns: String,
) {
    saves_columns(world, username, name, columns).await;
    done(world);
}

fn odd_name(description: &str) -> String {
    match description {
        "vacío" => String::new(),
        "solo espacios" => "   ".to_owned(),
        "de 64 caracteres" => "ñ".repeat(64),
        "de 65 caracteres" => "ñ".repeat(65),
        "con un salto de línea" => "Uno\nDos".to_owned(),
        "con el carácter nulo" => "Uno\0".to_owned(),
        other => panic!("unknown name {other:?}"),
    }
}

#[when(regex = r#"^"([^"]+)" guarda un filtro cuyo nombre es (.+)$"#)]
async fn saves_odd_name(world: &mut SearchWorld, username: String, description: String) {
    let draft = draft(&odd_name(&description), "", false);
    save(world, &username, draft).await;
}

#[when(expr = "{string} comparte su filtro {string}")]
async fn shares(world: &mut SearchWorld, username: String, name: String) {
    let filter = stored(world, &name).await;
    let draft = draft(&name, &filter.query().written(Language::English), true);
    edit(world, &username, &name, filter.revision(), draft).await;
}

#[when(expr = "{string} deja de compartir su filtro {string}")]
async fn unshares(world: &mut SearchWorld, username: String, name: String) {
    let filter = stored(world, &name).await;
    let draft = draft(&name, &filter.query().written(Language::English), false);
    edit(world, &username, &name, filter.revision(), draft).await;
}

#[given(expr = "que {string} pasó a ser solo lectura")]
fn becomes_reader(world: &mut SearchWorld, name: String) {
    let account = world.account(&name);
    world.access.grant(
        account,
        world.organization,
        world.project,
        &[SearchAction::View],
    );
}

#[when(expr = "{string} cambia el nombre de {string} a {string} desde la revisión {int}")]
async fn renames(
    world: &mut SearchWorld,
    username: String,
    from: String,
    to: String,
    revision: u64,
) {
    rename(world, &username, &from, &to, revision).await;
}

#[given(expr = "que {string} cambió el nombre de {string} a {string} desde la revisión {int}")]
async fn has_renamed(
    world: &mut SearchWorld,
    username: String,
    from: String,
    to: String,
    revision: u64,
) {
    rename(world, &username, &from, &to, revision).await;
    done(world);
}

#[when(regex = r#"^"([^"]+)" guarda otra vez lo mismo en "([^"]+)" con la búsqueda «(.*)»$"#)]
async fn saves_the_same(world: &mut SearchWorld, username: String, name: String, query: String) {
    let filter = stored(world, &name).await;
    let draft = draft(&name, &query, filter.is_shared());
    edit(world, &username, &name, filter.revision(), draft).await;
}

#[when(expr = "{string} borra el filtro {string}")]
async fn deletes(world: &mut SearchWorld, username: String, name: String) {
    let actor = world.account(&username);
    let id = world.filter_ids[&name];
    let deleted = DeleteFilter::new(
        &world.filters,
        &world.access,
        &SilentFilterEvents,
        &world.clock,
        &world.ids,
    )
    .execute(actor, world.organization, world.project, id)
    .await;
    world.asked = Some(deleted);
}

#[when(expr = "{string} lista los filtros")]
async fn lists(world: &mut SearchWorld, username: String) {
    let listed = listed(world, &username).await;
    world.asked = Some(listed.map(|_| ()));
}

#[given(expr = "que {string} guardó {int} filtros")]
async fn has_saved_many(world: &mut SearchWorld, username: String, count: usize) {
    assert_eq!(count, MAX_FILTERS_PER_OWNER);
    for number in 0..count {
        save(
            world,
            &username,
            draft(&format!("Filtro {number}"), "", false),
        )
        .await;
        done(world);
    }
}

#[given(expr = "que el sprint {string} pasó a llamarse {string}")]
fn sprint_renamed(world: &mut SearchWorld, from: String, to: String) {
    for sprint in &mut world.searchable.sprints {
        if sprint.name == from {
            sprint.name.clone_from(&to);
        }
    }
}

#[when(expr = "{string} ejecuta el filtro {string}")]
async fn runs(world: &mut SearchWorld, username: String, name: String) {
    let actor = world.account(&username);
    let text = stored(world, &name)
        .await
        .query()
        .written(Language::Spanish);
    world.issues.put(world.project, world.searchable.clone());
    let found = SearchIssues::new(&world.issues, &world.access, &world.clock)
        .execute(actor, world.organization, world.project, &text)
        .await;
    world.found = Some(found);
}

#[then(expr = "se guarda el filtro {string} con la revisión {int}")]
async fn is_saved(world: &mut SearchWorld, name: String, revision: u64) {
    done(world);
    let filter = stored(world, &name).await;
    assert_eq!(filter.name().as_str(), name);
    assert_eq!(filter.revision(), revision);
}

#[then(expr = "se guarda el filtro con la revisión {int}")]
fn some_is_saved(world: &mut SearchWorld, revision: u64) {
    done(world);
    assert_eq!(world.saved.as_ref().unwrap().revision(), revision);
}

#[then("el filtro tiene las columnas por defecto")]
fn default_columns(world: &mut SearchWorld) {
    assert_eq!(world.saved.as_ref().unwrap().columns(), &Columns::default());
}

#[then(expr = "el filtro tiene las columnas {string}")]
fn has_columns(world: &mut SearchWorld, expected: String) {
    let columns: Vec<_> = world
        .saved
        .as_ref()
        .unwrap()
        .columns()
        .as_slice()
        .iter()
        .map(|column| column.as_str())
        .collect();
    assert_eq!(columns.join(", "), expected);
}

async fn names(world: &mut SearchWorld, username: &str) -> String {
    let filters = listed(world, username).await.unwrap();
    let names: Vec<_> = filters
        .iter()
        .map(|filter| filter.name().as_str().to_owned())
        .collect();
    names.join(", ")
}

#[then(expr = "{string} ve los filtros {string}")]
async fn sees(world: &mut SearchWorld, username: String, expected: String) {
    assert_eq!(names(world, &username).await, expected);
}

#[then(expr = "{string} no ve ningún filtro")]
async fn sees_none(world: &mut SearchWorld, username: String) {
    assert_eq!(names(world, &username).await, "");
}

fn refusal(world: &SearchWorld) -> &FilterError {
    match &world.asked {
        Some(Err(error)) => error,
        other => panic!("nothing was rejected: {other:?}"),
    }
}

#[then("no está permitido")]
fn not_allowed(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &FilterError::NotAllowed);
}

#[then("no existe el proyecto")]
fn no_project(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &FilterError::NotFound);
}

#[then("no existe el filtro")]
fn no_filter(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &FilterError::FilterNotFound);
}

#[then("alguien lo cambió entretanto")]
fn changed(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &FilterError::ChangedMeanwhile);
}

#[then("ya tiene demasiados filtros")]
fn too_many(world: &mut SearchWorld) {
    assert_eq!(refusal(world), &FilterError::TooMany);
}

#[then(regex = r"^el filtro se rechaza porque (.+)$")]
fn violation(world: &mut SearchWorld, reason: String) {
    let expected = match reason.as_str() {
        "falta el nombre" => FilterViolation::NameMissing,
        "el nombre es demasiado largo" => FilterViolation::NameTooLong,
        "el nombre tiene un carácter no válido" => FilterViolation::NameInvalidCharacter,
        "las columnas no valen" => FilterViolation::ColumnsInvalid,
        other => panic!("unknown reason {other:?}"),
    };
    assert_eq!(refusal(world), &FilterError::Violation(expected));
}

#[then(expr = "la búsqueda no se entiende en la posición {int}")]
fn not_a_query(world: &mut SearchWorld, at: usize) {
    let FilterError::Query(error) = refusal(world) else {
        panic!("not a query error: {:?}", world.asked);
    };
    assert_eq!(error.at, at);
}

#[then(regex = r#"^el filtro "([^"]+)" se lee en (inglés|español) como «(.*)»$"#)]
async fn reads(world: &mut SearchWorld, name: String, language: String, expected: String) {
    let language = if language == "inglés" {
        Language::English
    } else {
        Language::Spanish
    };
    assert_eq!(
        stored(world, &name).await.query().written(language),
        expected
    );
}

#[then(expr = "el proyecto no tiene el valor {string}")]
fn unknown_value(world: &mut SearchWorld, term: String) {
    let Some(Err(SearchIssuesError::UnknownValue(unknown))) = &world.found else {
        panic!("not an unknown value: {:?}", world.found);
    };
    assert_eq!(unknown.term, term);
}

#[then(expr = "se emitieron los eventos {string}")]
fn events(world: &mut SearchWorld, expected: String) {
    let names: Vec<_> = world
        .filters
        .stored_events()
        .iter()
        .map(FilterEvent::name)
        .collect();
    assert_eq!(names.join(", "), expected);
}

#[then(expr = "ningún evento dice {string}, {string} ni {string}")]
fn events_say_nothing(world: &mut SearchWorld, first: String, second: String, third: String) {
    let events = world.filters.stored_events();
    assert_eq!(events.len(), 3);
    let written = format!("{events:?}");
    for word in [first, second, third] {
        assert!(!written.contains(&word), "{word} in {written}");
    }
}
