//! State-machine steps for the sprints tab (E6-1). The browser DOM is
//! checked by the web smoke test, not reimplemented in this test double.

use ceiba_ui::gateway::{Sprint, SprintState};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::screens::sprints::{SprintFormError, SprintFormNotice, SprintStartNotice};
use ceiba_ui::{Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, FakeProject, FakeServer};

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected a loaded project, got {other:?}"),
    }
}

fn sprint<'a>(world: &'a UiWorld, name: &str) -> &'a Sprint {
    match page(world).sprints() {
        Loadable::Loaded(sprints) => sprints
            .iter()
            .find(|sprint| sprint.name == name)
            .unwrap_or_else(|| panic!("no sprint named {name:?}")),
        other => panic!("expected loaded sprints, got {other:?}"),
    }
}

pub(crate) fn add_sprint(
    server: &FakeServer,
    key: &str,
    name: String,
    goal: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
) {
    let id = server.new_id();
    server.with_project(key, |project: &mut FakeProject| {
        let sequence = project.next_sprint;
        project.next_sprint += 1;
        let now = format!("2026-01-01T00:00:{sequence:02}Z");
        project.sprints.push(Sprint {
            id,
            name,
            goal,
            start_date,
            end_date,
            state: SprintState::Planned,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
        });
    });
}

pub(crate) fn add_active_sprint(server: &FakeServer, key: &str, name: String) {
    add_sprint(
        server,
        key,
        name,
        None,
        Some("2026-11-17".to_owned()),
        Some("2026-11-30".to_owned()),
    );
    server.with_project(key, |project| {
        let active = project.sprints.last_mut().expect("sprint was not added");
        active.state = SprintState::Active;
        active.revision += 1;
    });
}

async fn open_sprints(world: &mut UiWorld, key: &str) {
    world.go(Route::Projects).await;
    let id = world.server.with_project(key, |project| project.id.clone());
    // Straight to the tab: opening the board first would also read the
    // sprints (E6-2, D55) and take the answer a scenario prepared for the
    // tab.
    world.send(Msg::Navigate(Route::ProjectSprints(id))).await;
}

#[given(
    regex = r#"^que el proyecto "([^\"]*)" tiene un sprint planificado llamado "([^\"]*)" con inicio "([^\"]*)" y fin "([^\"]*)"$"#
)]
fn planned_sprint_with_dates(
    world: &mut UiWorld,
    key: String,
    name: String,
    start_date: String,
    end_date: String,
) {
    add_sprint(
        &world.server,
        &key,
        name,
        Some("Objetivo del sprint".to_owned()),
        Some(start_date),
        Some(end_date),
    );
}

#[given(expr = "que el proyecto {string} tiene un sprint planificado llamado {string} sin fechas")]
fn planned_sprint_without_dates(world: &mut UiWorld, key: String, name: String) {
    add_sprint(&world.server, &key, name, None, None, None);
}

#[given(expr = "que el proyecto {string} tiene un sprint planificado llamado {string}")]
fn planned_sprint(world: &mut UiWorld, key: String, name: String) {
    add_sprint(&world.server, &key, name, None, None, None);
}

#[given(regex = r#"^que el proyecto "([^\"]*)" tiene el sprint activo "([^\"]*)" con fechas$"#)]
fn active_sprint(world: &mut UiWorld, key: String, name: String) {
    add_active_sprint(&world.server, &key, name);
}

#[given(expr = "que el servidor rechaza la siguiente escritura con {string}")]
fn create_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::CreateSprint, crate::support::refusal(code));
}

#[given(expr = "que el servidor rechaza la siguiente edición de sprint con {string}")]
fn edit_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::EditSprint, crate::support::refusal(code.clone()));
}

#[given(expr = "que el servidor rechaza el siguiente inicio de sprint con {string}")]
fn start_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::StartSprint, crate::support::refusal(code));
}

#[given("que el servidor no responde a la siguiente creación de sprint")]
fn create_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::CreateSprint);
}

#[given("que el servidor no responde al siguiente inicio de sprint")]
fn start_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::StartSprint);
}

#[given(expr = "que el servidor responde {string} al pedir la lista de sprints")]
#[when(expr = "el servidor responde {string} al pedir la lista de sprints")]
fn list_sprints_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::ListSprints, crate::support::refusal(code));
}

#[when(expr = "abre el proyecto {string} y pulsa la pestaña «Sprints»")]
#[when(expr = "abre la pestaña «Sprints» del proyecto {string}")]
async fn open_sprints_step(world: &mut UiWorld, key: String) {
    open_sprints(world, &key).await;
}

#[when("pulsa «Crear sprint»")]
async fn press_create_sprint(world: &mut UiWorld) {
    world.send(Msg::NewSprintPressed).await;
}

#[when(regex = r#"^pulsa «Editar» en el sprint "([^\"]*)"$"#)]
async fn press_edit_sprint(world: &mut UiWorld, name: String) {
    let id = sprint(world, &name).id.clone();
    world.send(Msg::EditSprintPressed(id)).await;
}

#[when(regex = r#"^pulsa «Iniciar» en el sprint "([^\"]*)"$"#)]
async fn press_start_sprint(world: &mut UiWorld, name: String) {
    let id = sprint(world, &name).id.clone();
    world.send(Msg::StartSprintPressed(id)).await;
}

#[when(regex = r#"^pulsa «Iniciar» en el sprint "([^\"]*)" y confirma$"#)]
async fn press_and_confirm_start(world: &mut UiWorld, name: String) {
    press_start_sprint(world, name).await;
    world.send(Msg::SprintStartConfirmed).await;
}

#[when(regex = r#"^confirma «Iniciar sprint» en el sprint "([^\"]*)"$"#)]
async fn confirm_start_sprint(world: &mut UiWorld, name: String) {
    press_and_confirm_start(world, name).await;
}

#[when("quita una fecha y pulsa «Guardar» en el diálogo de sprint")]
async fn clear_date_and_save_sprint(world: &mut UiWorld) {
    world.send(Msg::SprintStartDateTyped(String::new())).await;
    world.send(Msg::SprintSubmitted).await;
}

#[when(regex = r#"^edita el sprint "([^\"]*)" y pulsa «Guardar»$"#)]
async fn edit_and_save_sprint(world: &mut UiWorld, name: String) {
    press_edit_sprint(world, name).await;
    world.send(Msg::SprintSubmitted).await;
}

#[when(expr = "escribe como nombre del sprint una cadena de 65 caracteres")]
async fn type_long_sprint_name(world: &mut UiWorld) {
    world.send(Msg::SprintNameTyped("a".repeat(65))).await;
}

#[when(expr = "escribe el nombre del sprint {string}")]
async fn type_sprint_name(world: &mut UiWorld, name: String) {
    world.send(Msg::SprintNameTyped(name)).await;
}

#[when(regex = r"^pulsa «Guardar» en el diálogo de sprint$")]
#[when(regex = r"^pulsa «Guardar»$")]
async fn save_sprint(world: &mut UiWorld) {
    world.send(Msg::SprintSubmitted).await;
}

#[then("está en la pestaña «Sprints» con su propia dirección")]
fn sees_project_tabs(world: &mut UiWorld) {
    assert_eq!(
        page(world).tab(),
        ceiba_ui::screens::project::ProjectTab::Sprints
    );
    assert!(matches!(world.app().route(), Route::ProjectSprints(_)));
}

#[then(regex = r#"^el sprint "([^\"]*)" tiene inicio "([^\"]*)" y fin "([^\"]*)"$"#)]
fn sprint_dates(world: &mut UiWorld, name: String, start: String, end: String) {
    let sprint = sprint(world, &name);
    assert_eq!(sprint.start_date.as_deref(), Some(start.as_str()));
    assert_eq!(sprint.end_date.as_deref(), Some(end.as_str()));
}

#[then(regex = r#"^el sprint "([^\"]*)" está planificado$"#)]
fn sprint_is_planned(world: &mut UiWorld, name: String) {
    assert_eq!(sprint(world, &name).state, SprintState::Planned);
}

#[then(regex = r#"^el sprint "([^\"]*)" no tiene fechas$"#)]
fn sprint_has_no_dates(world: &mut UiWorld, name: String) {
    let sprint = sprint(world, &name);
    assert_eq!(sprint.start_date, None);
    assert_eq!(sprint.end_date, None);
}

#[then("se abre el diálogo para crear un sprint")]
fn create_dialog_open(world: &mut UiWorld) {
    assert!(
        page(world)
            .sprint_form()
            .is_some_and(|form| !form.is_editing())
    );
}

#[then(expr = "el nombre inicial es {string}")]
fn initial_sprint_name(world: &mut UiWorld, name: String) {
    assert_eq!(
        page(world).sprint_form().map(|form| form.name()),
        Some(name.as_str())
    );
}

#[then(regex = r"^el diálogo ofrece los campos «Nombre», «Objetivo», «Inicio» y «Fin»$")]
fn sprint_dialog_fields(world: &mut UiWorld) {
    let form = page(world)
        .sprint_form()
        .expect("sprint dialog is not open");
    assert_eq!(form.name(), "PC Sprint 2");
    assert_eq!(form.goal(), "");
    assert_eq!(form.start_date(), "");
    assert_eq!(form.end_date(), "");
}

#[then(regex = r#"^se abre el diálogo de sprint con el nombre "([^\"]*)"$"#)]
fn edit_dialog_open(world: &mut UiWorld, name: String) {
    let form = page(world)
        .sprint_form()
        .expect("sprint dialog is not open");
    assert!(form.is_editing());
    assert_eq!(form.name(), name);
}

#[then("el diálogo muestra el objetivo y las fechas guardadas del sprint")]
fn edit_dialog_has_saved_values(world: &mut UiWorld) {
    let form = page(world)
        .sprint_form()
        .expect("sprint dialog is not open");
    assert_eq!(form.goal(), "Objetivo del sprint");
    assert_eq!(form.start_date(), "2026-12-01");
    assert_eq!(form.end_date(), "2026-12-14");
}

#[then(regex = r#"^ve el sprint "([^\"]*)"$"#)]
fn sees_sprint(world: &mut UiWorld, name: String) {
    assert_eq!(sprint(world, &name).name, name);
}

#[then(regex = r#"^ve «Iniciar» en el sprint planificado "([^\"]*)"$"#)]
fn sees_start_on_planned_sprint(world: &mut UiWorld, name: String) {
    let id = &sprint(world, &name).id;
    assert!(page(world).can_start_sprint(id));
}

#[then(regex = r#"^no ve «Iniciar» en el sprint activo "([^\"]*)"$"#)]
fn does_not_see_start_on_active_sprint(world: &mut UiWorld, name: String) {
    let id = &sprint(world, &name).id;
    assert!(!page(world).can_start_sprint(id));
}

#[then(
    regex = r#"^se abre la confirmación «Iniciar sprint» con nombre "([^\"]*)" e inicio "([^\"]*)" y fin "([^\"]*)"$"#
)]
fn start_confirmation_open(world: &mut UiWorld, name: String, start: String, end: String) {
    let confirmation = page(world)
        .sprint_start()
        .expect("start confirmation is not open");
    let sprint = confirmation.sprint();
    assert_eq!(sprint.name, name);
    assert_eq!(sprint.start_date.as_deref(), Some(start.as_str()));
    assert_eq!(sprint.end_date.as_deref(), Some(end.as_str()));
}

#[then("la confirmación ofrece «Iniciar sprint» y «Cancelar»")]
fn start_confirmation_actions(world: &mut UiWorld) {
    assert!(page(world).sprint_start().is_some());
}

#[then("se cierra la confirmación")]
fn start_confirmation_closed(world: &mut UiWorld) {
    assert!(page(world).sprint_start().is_none());
}

#[then(regex = r#"^el sprint "([^\"]*)" aparece activo$"#)]
fn sprint_appears_active(world: &mut UiWorld, name: String) {
    assert_eq!(sprint(world, &name).state, SprintState::Active);
}

#[then("no ve «Crear sprint» ni «Editar»")]
fn no_sprint_actions(world: &mut UiWorld) {
    assert!(!page(world).manages_planning());
    assert!(page(world).sprint_form().is_none());
}

#[then("no ve acciones de sprint, incluido «Iniciar»")]
fn no_sprint_actions_including_start(world: &mut UiWorld) {
    assert!(!page(world).manages_planning());
    assert!(!page(world).can_start_sprint(&sprint(world, "Sprint 1").id));
    assert!(page(world).sprint_form().is_none());
}

#[then("ve junto al nombre que no puede pasar de 64 caracteres")]
fn name_error_shown(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_form().and_then(|form| form.error()),
        Some(SprintFormError::NameTooLong)
    );
}

#[then(
    "ve el aviso «Alguien cambió el sprint mientras tanto. Volvimos a cargar la lista; inténtalo otra vez.»"
)]
fn sprint_notice(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_form().and_then(|form| form.notice()),
        Some(SprintFormNotice::ChangedMeanwhile)
    );
}

#[then("ve el aviso de cambio al iniciar")]
fn start_changed_notice(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_notice(),
        Some(SprintStartNotice::ChangedMeanwhile)
    );
}

#[then("ve el aviso de resultado incierto al iniciar")]
fn start_unreachable_notice(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_notice(),
        Some(SprintStartNotice::Unreachable)
    );
}

#[then("ve el aviso de que ya hay otro sprint activo")]
fn another_sprint_active_notice(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_notice(),
        Some(SprintStartNotice::AnotherSprintActive)
    );
}

#[then("ve el aviso de que el sprint ya está activo")]
fn sprint_already_active_notice(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_notice(),
        Some(SprintStartNotice::AlreadyActive)
    );
}

#[then("ve el aviso de que el sprint ya está cerrado al iniciar")]
fn sprint_closed_start_notice(world: &mut UiWorld) {
    assert_eq!(page(world).sprint_notice(), Some(SprintStartNotice::Closed));
}

#[then("ve el aviso de fechas requeridas al iniciar")]
fn sprint_start_dates_required_notice(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_notice(),
        Some(SprintStartNotice::DatesRequired)
    );
}

#[then("se vuelve a pedir la lista de sprints")]
fn sprints_requested_again(world: &mut UiWorld) {
    assert!(world.server.count(Call::ListSprints) >= 2);
}

#[then("ve el aviso «No sabemos si se guardó.»")]
fn uncertain_save_notice(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_form().and_then(|form| form.notice()),
        Some(SprintFormNotice::Unreachable)
    );
}

#[then("se envió una sola petición para crear el sprint")]
fn one_create_sprint_request(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::CreateSprint), 1);
}

#[then("se envió una sola petición para iniciar un sprint")]
fn one_start_sprint_request(world: &mut UiWorld) {
    assert_eq!(world.server.start_requests.borrow().len(), 1);
}

#[then(expr = "se vuelve a pedir el proyecto {string}")]
fn project_requested_again(world: &mut UiWorld, _key: String) {
    assert!(world.server.count(Call::OpenProject) >= 2);
}

#[then("ya no se muestran los controles para gestionar sprints")]
fn management_controls_hidden(world: &mut UiWorld) {
    assert!(!page(world).manages_planning());
    assert!(page(world).sprint_form().is_none());
}

#[then(expr = "la vista del proyecto es {string}")]
fn project_view(world: &mut UiWorld, view: String) {
    assert_eq!(view, "NotFound");
    assert!(matches!(
        world.app().screen(),
        Screen::Project(ProjectView::NotFound)
    ));
}

#[then(regex = r#"^la vista recibe el nombre "([^\"]*)" tal cual$"#)]
fn name_reaches_the_view_unchanged(world: &mut UiWorld, name: String) {
    assert_eq!(sprint(world, &name).name, name);
}

#[when("el navegador no puede leer una de las fechas al pulsar «Guardar»")]
async fn unreadable_date_on_save(world: &mut UiWorld) {
    world.send(Msg::SprintDateUnreadable).await;
}

#[then("ve junto a las fechas que hay que escribir una fecha válida")]
fn date_error_shown(world: &mut UiWorld) {
    let form = page(world)
        .sprint_form()
        .expect("sprint dialog is not open");
    assert_eq!(form.error(), Some(SprintFormError::DateMalformed));
    assert!(!form.is_sending());
}

#[then("ve junto a las fechas que un sprint activo necesita inicio y fin")]
fn active_sprint_dates_required_error(world: &mut UiWorld) {
    let form = page(world)
        .sprint_form()
        .expect("sprint dialog is not open");
    assert_eq!(form.error(), Some(SprintFormError::DatesRequired));
}

#[then("no se envió ninguna edición de sprint")]
fn no_sprint_edit_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::EditSprint), 0);
}

#[then("ve el aviso de que el sprint ya está cerrado")]
fn closed_notice(world: &mut UiWorld) {
    assert_eq!(
        page(world).sprint_form().and_then(|form| form.notice()),
        Some(SprintFormNotice::Closed)
    );
}

#[then("la lista de sprints no se pudo cargar")]
fn sprints_failed(world: &mut UiWorld) {
    assert!(matches!(page(world).sprints(), Loadable::Failed));
}

#[when("pulsa «Reintentar» en la lista de sprints")]
async fn retry_sprints(world: &mut UiWorld) {
    world.send(Msg::RetrySprintsPressed).await;
}
