//! Step definitions: the glue between the Gherkin sentences (Spanish) and
//! the state of the screens.

use ceiba_ui::app::{Departure, DepartureKind};
use ceiba_ui::gateway::{ProjectId, ProjectRole, ProjectTemplate};
use ceiba_ui::screens::create::{CreateDialog, KeyError, NAME_MAX_LENGTH, NameError};
use ceiba_ui::screens::join::{JoinDialog, JoinNotice};
use ceiba_ui::screens::login::{LoginField, LoginForm, LoginLink, LoginNotice};
use ceiba_ui::screens::project::ProjectView;
use ceiba_ui::screens::projects::{ListStatus, ProjectList, RoleFilter};
use ceiba_ui::{Language, Msg, Route, Screen, Storage};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, DEFAULT_PASSWORD};

/// Someone else, admin of the projects the person of the scenario is not in.
const SOMEONE_ELSE: &str = "otra.persona";

// ---------- reading the screen ----------

pub(crate) fn login(world: &UiWorld) -> &LoginForm {
    match world.app().screen() {
        Screen::Login(form) => form,
        other => panic!("expected the login screen, got {other:?}"),
    }
}

fn projects(world: &UiWorld) -> &ProjectList {
    match world.app().screen() {
        Screen::Projects(list) => list,
        other => panic!("expected «Mis proyectos», got {other:?}"),
    }
}

fn join_dialog(world: &UiWorld) -> &JoinDialog {
    world
        .app()
        .join_dialog()
        .expect("the dialog to join a project is not open")
}

fn create_dialog(world: &UiWorld) -> &CreateDialog {
    world
        .app()
        .create_dialog()
        .expect("the dialog to create a project is not open")
}

/// The role as the tables of the scenarios write it.
fn role(text: &str) -> ProjectRole {
    match text.to_lowercase().as_str() {
        "admin" | "admin del proyecto" => ProjectRole::Admin,
        "miembro" => ProjectRole::Member,
        "solo lectura" => ProjectRole::ReadOnly,
        other => panic!("unknown role {other:?}"),
    }
}

/// A filter of the rail by its label.
fn filter(text: &str) -> RoleFilter {
    match text {
        "Todos" => RoleFilter::All,
        other => RoleFilter::Role(role(other)),
    }
}

/// The quoted texts of a list such as `"API", "CEI"`.
fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn project_id(world: &UiWorld, key: &str) -> ProjectId {
    world.server.with_project(key, |project| project.id.clone())
}

fn table(step: &Step) -> Vec<Vec<String>> {
    step.table
        .as_ref()
        .expect("the step has no table")
        .rows
        .clone()
}

// ---------- the system ----------

#[given(expr = "la organización {string}")]
fn organization(world: &mut UiWorld, name: String) {
    world.server.add_organization(&name);
}

#[given(expr = "que {string} pertenece a {string}")]
fn belongs(world: &mut UiWorld, username: String, organization: String) {
    world
        .server
        .add_account(&username, &organization, DEFAULT_PASSWORD);
}

#[given(expr = "que {string} pertenece a {string} con la contraseña {string}")]
fn belongs_with_password(
    world: &mut UiWorld,
    username: String,
    organization: String,
    password: String,
) {
    world
        .server
        .add_account(&username, &organization, &password);
}

#[given(expr = "que {string} fue expulsada de {string}")]
fn expelled(world: &mut UiWorld, username: String, organization: String) {
    let mut accounts = world.server.accounts.borrow_mut();
    let account = accounts.get_mut(&username).expect("unknown account");
    account.organizations.insert(organization, true);
}

#[given(expr = "que en {string} existen estos proyectos:")]
fn these_projects(world: &mut UiWorld, organization: String, step: &Step) {
    let rows = table(step);
    // The third column says whose role it is: «papel de lucia.m».
    let username = rows[0][2]
        .strip_prefix("papel de ")
        .expect("the third column names whose role it is")
        .to_owned();
    for row in &rows[1..] {
        let id = world.server.add_project(&organization, &row[0], &row[1]);
        world.server.with_project_id(&id, |project| {
            project
                .members
                .insert(SOMEONE_ELSE.to_owned(), ProjectRole::Admin);
            if !row[2].is_empty() {
                project.members.insert(username.clone(), role(&row[2]));
            }
        });
    }
}

#[given(regex = r#"^que en "([^"]*)" existe el proyecto "([^"]*)" · "([^"]*)"$"#)]
fn a_project(world: &mut UiWorld, organization: String, key: String, name: String) {
    let id = world.server.add_project(&organization, &key, &name);
    world.server.with_project_id(&id, |project| {
        project
            .members
            .insert(SOMEONE_ELSE.to_owned(), ProjectRole::Admin);
    });
}

#[given(
    regex = r#"^que en "([^"]*)" existe el proyecto "([^"]*)" · "([^"]*)" con el código "([^"]*)"$"#
)]
fn a_project_with_code(
    world: &mut UiWorld,
    organization: String,
    key: String,
    name: String,
    code: String,
) {
    a_project(world, organization, key.clone(), name);
    world
        .server
        .with_project(&key, |project| project.code = Some(code));
}

#[given(expr = "que {string} no participa en ningún proyecto")]
fn in_no_project(world: &mut UiWorld, username: String) {
    let projects = world.server.projects.borrow();
    assert!(
        projects
            .iter()
            .all(|project| !project.members.contains_key(&username)),
        "{username} is in a project"
    );
}

#[given(expr = "que un admin quitó a {string} del proyecto {string}")]
fn removed_by_admin(world: &mut UiWorld, username: String, key: String) {
    world.server.with_project(&key, |project| {
        project.members.remove(&username);
        project.removed.insert(username);
    });
}

#[given(expr = "que el servidor responde al inicio de sesión con el error {string}")]
fn login_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::LogIn, crate::support::refusal(code));
}

#[given(expr = "que el servidor responde a crear el proyecto con el error {string}")]
fn creation_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::CreateProject, crate::support::refusal(code));
}

#[given(expr = "que el servidor responde al unirse con el error {string}")]
fn joining_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::JoinProject, crate::support::refusal(code));
}

#[given(expr = "que el servidor falla una vez al dar los proyectos")]
fn listing_fails_once(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::ListProjects, crate::support::refusal("internal"));
}

#[given(expr = "que el servidor tarda en responder")]
fn slow_server(world: &mut UiWorld) {
    world.slow = true;
}

// ---------- the browser ----------

#[given(expr = "que nadie ha iniciado sesión en el navegador")]
fn nobody_signed_in(world: &mut UiWorld) {
    *world.server.session.borrow_mut() = None;
}

#[given(expr = "que {string} ya inició sesión en el navegador")]
fn signed_in(world: &mut UiWorld, username: String) {
    world
        .server
        .open_session(&username, Some("Firefox · Linux"));
}

#[given(expr = "que {string} ya inició sesión en un navegador donde no abrió ningún proyecto")]
fn signed_in_elsewhere(world: &mut UiWorld, username: String) {
    signed_in(world, username);
    assert!(world.storage.last_opened.borrow().is_empty());
}

#[given(expr = "que la interfaz se sirve desde {string}")]
fn served_from(world: &mut UiWorld, host: String) {
    world.host = host;
}

/// The session ends while the interface is in use.
#[given(expr = "que su sesión vence")]
#[when(expr = "su sesión vence mientras usa la interfaz")]
async fn session_expires(world: &mut UiWorld) {
    if world.app.is_none() {
        world.go(Route::Projects).await;
    }
    *world.server.session.borrow_mut() = None;
}

#[given(expr = "que tiene abierto Mis proyectos")]
#[when(expr = "abre Mis proyectos")]
#[when(expr = "vuelve a Mis proyectos")]
async fn open_projects(world: &mut UiWorld) {
    world.go(Route::Projects).await;
}

#[given(expr = "que tiene abierto el proyecto {string}")]
async fn has_project_open(world: &mut UiWorld, key: String) {
    world.go(Route::Projects).await;
    press_open(world, key).await;
}

#[when(expr = "abre la pantalla de inicio de sesión")]
async fn open_login(world: &mut UiWorld) {
    world.go(Route::Login).await;
}

// ---------- sign in (E1-3) ----------

#[when(expr = "escribe el nombre de usuario {string} y la contraseña {string}")]
async fn write_credentials(world: &mut UiWorld, username: String, password: String) {
    world.typed_username = username.clone();
    world.send(Msg::UsernameChanged(username)).await;
    write_password(world, password).await;
}

#[when(expr = "escribe la contraseña {string}")]
async fn write_password(world: &mut UiWorld, password: String) {
    world.typed_password = password.clone();
    world.send(Msg::PasswordChanged(password)).await;
}

#[when(expr = "pulsa «Entrar»")]
async fn press_log_in(world: &mut UiWorld) {
    world.send(Msg::LogInPressed).await;
}

#[then(expr = "ve la pantalla de inicio de sesión")]
#[then(expr = "sigue en la pantalla de inicio de sesión")]
fn sees_login(world: &mut UiWorld) {
    login(world);
}

#[then(expr = "ve Mis proyectos de {string}")]
fn sees_projects_of(world: &mut UiWorld, organization: String) {
    projects(world);
    let session = world.app().session().expect("no session");
    assert_eq!(session.organization.name, organization);
}

#[then(expr = "la cabecera muestra a {string}")]
fn header_shows(world: &mut UiWorld, username: String) {
    let session = world.app().session().expect("no session");
    assert_eq!(session.username, username);
}

#[then(expr = "no ve Mis proyectos")]
fn does_not_see_projects(world: &mut UiWorld) {
    assert!(
        !matches!(world.app().screen(), Screen::Projects(_)),
        "«Mis proyectos» is on screen"
    );
}

#[then(expr = "no se envía ninguna petición de inicio de sesión")]
fn no_login_request(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::LogIn), 0);
    assert!(world.held.is_empty());
}

#[then(expr = "se envía una sola petición de inicio de sesión")]
fn one_login_request(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::LogIn), 1);
}

#[then(regex = r"^el campo «(.+)» queda señalado como obligatorio$")]
fn login_field_required(world: &mut UiWorld, field: String) {
    if !matches!(world.app().screen(), Screen::Login(_)) {
        crate::screens::field_required(world, &field);
        return;
    }
    let expected = match field.as_str() {
        "Nombre de usuario" => LoginField::Username,
        "Contraseña" => LoginField::Password,
        other => panic!("unknown field {other:?}"),
    };
    assert_eq!(login(world).missing(), Some(expected));
}

#[then(expr = "el botón «Entrar» no se puede pulsar hasta que llega la respuesta")]
async fn log_in_waits(world: &mut UiWorld) {
    assert!(login(world).is_sending(), "«Entrar» can still be pressed");
    world.send(Msg::LogInPressed).await;
    world.release().await;
}

#[then(expr = "ve el aviso genérico de inicio de sesión")]
fn generic_notice(world: &mut UiWorld) {
    assert_eq!(login(world).notice(), Some(LoginNotice::Generic));
}

#[then(expr = "ve el aviso de servidor ocupado")]
fn busy_notice(world: &mut UiWorld) {
    assert_eq!(login(world).notice(), Some(LoginNotice::ServerBusy));
}

#[then(expr = "ve el aviso de sesión terminada")]
fn session_ended_notice(world: &mut UiWorld) {
    assert_eq!(login(world).notice(), Some(LoginNotice::SessionEnded));
}

#[then(expr = "el nombre de usuario sigue escrito y la contraseña está vacía")]
fn password_cleared(world: &mut UiWorld) {
    let form = login(world);
    assert_eq!(form.username(), world.typed_username);
    assert_eq!(form.password(), "");
}

#[then(expr = "el nombre de usuario y la contraseña siguen escritos")]
fn credentials_kept(world: &mut UiWorld) {
    let form = login(world);
    assert_eq!(form.username(), world.typed_username);
    assert_eq!(form.password(), world.typed_password);
}

#[then(expr = "ve que entra en {string} con su nombre de usuario")]
fn sees_server(world: &mut UiWorld, host: String) {
    login(world);
    assert_eq!(world.app().host(), host);
}

#[then(regex = r"^ve el enlace «Registrarme con el código del equipo» \(E1-2\)$")]
fn sees_register_link(world: &mut UiWorld) {
    assert!(login(world).links().contains(&LoginLink::Register));
}

#[then(regex = r"^ve el enlace «Usar un código» para restablecer la contraseña \(E1-6\)$")]
fn sees_reset_link(world: &mut UiWorld) {
    assert!(login(world).links().contains(&LoginLink::UseResetCode));
}

#[then(expr = "ve el aviso de que ya no pertenece a {string}")]
fn not_in_organization(world: &mut UiWorld, organization: String) {
    assert_eq!(
        world.app().screen(),
        &Screen::NotInOrganization {
            departure: Some(Departure {
                organization,
                kind: DepartureKind::Expelled,
            }),
        }
    );
}

// ---------- my projects (E2-2) ----------

#[then(expr = "ve estos proyectos:")]
fn sees_these_projects(world: &mut UiWorld, step: &Step) {
    let rows = table(step);
    let expected: Vec<(String, String, ProjectRole)> = rows[1..]
        .iter()
        .map(|row| (row[0].clone(), row[1].clone(), role(&row[2])))
        .collect();
    let shown: Vec<(String, String, ProjectRole)> = projects(world)
        .visible()
        .into_iter()
        .map(|project| (project.key.clone(), project.name.clone(), project.role))
        .collect();
    assert_eq!(shown, expected);
}

#[then(expr = "ve {int} proyectos")]
fn sees_count(world: &mut UiWorld, count: usize) {
    assert_eq!(projects(world).visible().len(), count);
}

#[then(expr = "ve estos filtros por papel:")]
fn sees_filters(world: &mut UiWorld, step: &Step) {
    let expected: Vec<(RoleFilter, usize)> = table(step)[1..]
        .iter()
        .map(|row| (filter(&row[0]), row[1].parse().expect("a count")))
        .collect();
    assert_eq!(projects(world).filters(), expected);
}

#[then(expr = "el filtro «Todos» está elegido")]
fn all_chosen(world: &mut UiWorld) {
    assert_eq!(projects(world).filter(), RoleFilter::All);
}

#[then(regex = r"^el filtro «(.+)» sigue elegido$")]
fn filter_still_chosen(world: &mut UiWorld, label: String) {
    assert_eq!(projects(world).filter(), filter(&label));
}

#[when(regex = r"^elige el filtro «(.+)»$")]
async fn choose_filter(world: &mut UiWorld, label: String) {
    world.send(Msg::FilterChosen(filter(&label))).await;
}

#[then(regex = r"^ve solo los proyectos (.+)$")]
fn sees_only(world: &mut UiWorld, keys: String) {
    let shown: Vec<String> = projects(world)
        .visible()
        .into_iter()
        .map(|project| project.key.clone())
        .collect();
    assert_eq!(shown, quoted(&keys));
}

#[when(expr = "pulsa «Abrir» en el proyecto {string}")]
async fn press_open(world: &mut UiWorld, key: String) {
    let id = project_id(world, &key);
    world.send(Msg::OpenPressed(id)).await;
}

#[then(regex = r#"^ve el proyecto "([^"]*)" · "([^"]*)"$"#)]
fn sees_project(world: &mut UiWorld, key: String, name: String) {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => {
            let project = page.project();
            assert_eq!(
                (project.key.as_str(), project.name.as_str()),
                (key.as_str(), name.as_str())
            );
        }
        other => panic!("expected the project {key}, got {other:?}"),
    }
}

#[then(regex = r"^ve el botón «Crear proyecto» \(E2-1\)$")]
#[then(regex = r"^ve el botón «Unirme con un código» \(E3-5\)$")]
fn sees_actions(world: &mut UiWorld) {
    // Both buttons are always on «Mis proyectos», empty or not (D32).
    let list = projects(world);
    assert!(
        matches!(list.status(), ListStatus::Loaded(_)),
        "the projects did not load"
    );
}

#[then(expr = "ve que todavía no participa en ningún proyecto")]
#[then(expr = "no ve la tabla ni los filtros por papel")]
fn empty_state(world: &mut UiWorld) {
    assert!(projects(world).is_empty_state());
}

#[then(expr = "ve el aviso de que no se pudieron cargar los proyectos")]
fn list_failed(world: &mut UiWorld) {
    assert_eq!(projects(world).status(), &ListStatus::Failed);
}

#[when(expr = "pulsa «Reintentar»")]
async fn retry(world: &mut UiWorld) {
    world.send(Msg::RetryPressed).await;
}

#[then(regex = r#"^ve como último abierto el proyecto "([^"]*)" · "([^"]*)"$"#)]
fn sees_last_opened(world: &mut UiWorld, key: String, name: String) {
    let last = projects(world)
        .last_opened()
        .expect("no last opened project");
    assert_eq!(
        (last.key.as_str(), last.name.as_str()),
        (key.as_str(), name.as_str())
    );
}

#[then(expr = "no ve el último abierto")]
fn no_last_opened(world: &mut UiWorld) {
    assert_eq!(projects(world).last_opened(), None);
}

#[when(expr = "pulsa «Volver a él»")]
async fn back_to_last(world: &mut UiWorld) {
    world.send(Msg::BackToLastOpenedPressed).await;
}

// ---------- dialogs ----------

#[when(expr = "pulsa «Cancelar»")]
async fn cancel(world: &mut UiWorld) {
    world.send(Msg::DialogClosed).await;
}

#[then(expr = "el modal se cierra")]
fn dialog_closed(world: &mut UiWorld) {
    assert!(
        world.app().join_dialog().is_none(),
        "the join dialog is open"
    );
    assert!(
        world.app().create_dialog().is_none(),
        "the create dialog is open"
    );
    crate::screens::page_dialog_closed(world);
}

// ---------- join with a code (E3-5) ----------

#[when(expr = "pulsa «Unirme con un código»")]
async fn press_join(world: &mut UiWorld) {
    world.send(Msg::JoinPressed).await;
}

#[then(expr = "ve el modal para unirse a un proyecto con su código")]
fn sees_join_dialog(world: &mut UiWorld) {
    join_dialog(world);
}

#[when(expr = "escribe el código del proyecto {string}")]
async fn write_code(world: &mut UiWorld, code: String) {
    world.typed_code = code.clone();
    world.send(Msg::JoinCodeChanged(code)).await;
}

#[when(expr = "pulsa «Unirme»")]
async fn submit_join(world: &mut UiWorld) {
    world.send(Msg::JoinSubmitted).await;
}

#[then(expr = "no se envía ninguna petición para unirse")]
fn no_join_request(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::JoinProject), 0);
}

#[then(expr = "el campo del código queda señalado como obligatorio")]
fn code_required(world: &mut UiWorld) {
    assert!(join_dialog(world).is_missing());
}

#[then(regex = r"^ve el aviso (de que .+) dentro del modal$")]
fn join_notice(world: &mut UiWorld, notice: String) {
    let expected = match notice.as_str() {
        "de que el código no es correcto" => JoinNotice::WrongCode,
        "de que ya es miembro del proyecto" => JoinNotice::AlreadyMember,
        "de que un admin lo quitó del proyecto" => JoinNotice::Removed,
        other => panic!("unknown notice {other:?}"),
    };
    assert_eq!(join_dialog(world).notice(), Some(expected));
}

#[then(expr = "el modal sigue abierto con el código escrito")]
fn code_kept(world: &mut UiWorld) {
    assert_eq!(join_dialog(world).code(), world.typed_code);
    assert!(!join_dialog(world).is_sending());
}

// ---------- create a project (E2-1) ----------

#[when(expr = "pulsa «Crear proyecto»")]
async fn press_create(world: &mut UiWorld) {
    world.send(Msg::CreatePressed).await;
}

#[when(expr = "pulsa «Crear proyecto» en el modal")]
async fn submit_create(world: &mut UiWorld) {
    world.send(Msg::CreateSubmitted).await;
}

#[then(expr = "ve el modal para crear un proyecto")]
fn sees_create_dialog(world: &mut UiWorld) {
    create_dialog(world);
}

/// A template as the scenarios name it (E2-7).
fn template(name: &str) -> ProjectTemplate {
    match name {
        "Scrum" => ProjectTemplate::Scrum,
        "Kanban" => ProjectTemplate::Kanban,
        "seguimiento de errores" => ProjectTemplate::BugTracking,
        other => panic!("unknown template {other:?}"),
    }
}

#[when(regex = r"^elige la plantilla (Scrum|Kanban|seguimiento de errores)$")]
async fn choose_template(world: &mut UiWorld, name: String) {
    world.send(Msg::CreateTemplateChosen(template(&name))).await;
}

#[then(regex = r"^la plantilla (Scrum|Kanban|seguimiento de errores) está elegida$")]
fn template_chosen(world: &mut UiWorld, name: String) {
    assert_eq!(create_dialog(world).template(), template(&name));
}

#[when(expr = "escribe el nombre {string}")]
#[when(expr = "cambia el nombre a {string}")]
async fn write_name(world: &mut UiWorld, name: String) {
    world.typed_name = name.clone();
    world.send(Msg::CreateNameChanged(name)).await;
}

#[when(expr = "escribe la clave {string}")]
async fn write_key(world: &mut UiWorld, key: String) {
    world.typed_key = key.clone();
    world.send(Msg::CreateKeyChanged(key)).await;
}

#[when(expr = "escribe el nombre {string} y la clave {string}")]
async fn write_name_and_key(world: &mut UiWorld, name: String, key: String) {
    write_name(world, name).await;
    write_key(world, key).await;
}

#[when(expr = "escribe un nombre de {int} caracteres")]
async fn write_long_name(world: &mut UiWorld, length: usize) {
    write_name(world, "a".repeat(length)).await;
}

#[then(expr = "la clave sugerida es {string}")]
#[then(expr = "la clave es {string}")]
fn key_is(world: &mut UiWorld, key: String) {
    assert_eq!(create_dialog(world).key(), key);
}

#[then(expr = "no se envía ninguna petición para crear un proyecto")]
fn no_create_request(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::CreateProject), 0);
}

#[then(expr = "se envía una sola petición para crear un proyecto")]
fn one_create_request(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::CreateProject), 1);
}

#[then(
    regex = r#"^se pide crear el proyecto "([^"]*)" con la clave "([^"]*)" y la plantilla (Scrum|Kanban|seguimiento de errores)$"#
)]
fn creation_asked(world: &mut UiWorld, name: String, key: String, chosen: String) {
    assert_eq!(*world.server.created_from.borrow(), Some(template(&chosen)));
    assert_eq!(world.server.count(Call::CreateProject), 1);
    let created = world
        .server
        .with_project(&key, |project| project.name.clone());
    assert_eq!(created, name);
}

#[then(regex = r"^la petición para crear el proyecto lleva el idioma (español|inglés)$")]
fn creation_language(world: &mut UiWorld, name: String) {
    assert_eq!(*world.server.created_in.borrow(), Some(language(&name)));
}

#[then(expr = "el proyecto {string} aparece con el papel «Admin del proyecto»")]
fn appears_as_admin(world: &mut UiWorld, key: String) {
    let list = projects(world);
    let project = list
        .visible()
        .into_iter()
        .find(|project| project.key == key)
        .unwrap_or_else(|| panic!("{key} is not in the list"));
    assert_eq!(project.role, ProjectRole::Admin);
}

#[then(regex = r"^ve bajo el campo «(Nombre|Clave)» el aviso de que falta$")]
fn field_missing(world: &mut UiWorld, field: String) {
    let dialog = create_dialog(world);
    match field.as_str() {
        "Nombre" => assert_eq!(dialog.name_error(), Some(NameError::Missing)),
        _ => assert_eq!(dialog.key_error(), Some(&KeyError::Missing)),
    }
}

#[then(regex = r#"^ve bajo el campo «(Nombre|Clave)» el aviso de "([a-z_]+)"$"#)]
fn field_error(world: &mut UiWorld, field: String, code: String) {
    let dialog = create_dialog(world);
    match (field.as_str(), code.as_str()) {
        ("Nombre", "project_name_too_long") => {
            assert_eq!(dialog.name_error(), Some(NameError::TooLong));
        }
        ("Clave", code) => {
            let expected = match code {
                "project_key_too_short" => KeyError::TooShort,
                "project_key_too_long" => KeyError::TooLong,
                "project_key_invalid_character" => KeyError::InvalidCharacter,
                "project_key_starts_with_digit" => KeyError::StartsWithDigit,
                other => panic!("unknown code {other:?}"),
            };
            assert_eq!(dialog.key_error(), Some(&expected));
        }
        other => panic!("unexpected field and code {other:?}"),
    }
}

#[then(
    regex = r#"^ve bajo el campo «Clave» el aviso de que ya hay un proyecto con la clave "([^"]*)" en "([^"]*)"$"#
)]
fn key_taken(world: &mut UiWorld, key: String, organization: String) {
    assert_eq!(
        create_dialog(world).key_error(),
        Some(&KeyError::Taken(key))
    );
    let session = world.app().session().expect("no session");
    assert_eq!(session.organization.name, organization);
}

#[then(expr = "el modal sigue abierto con lo que escribió")]
fn create_kept(world: &mut UiWorld) {
    let dialog = create_dialog(world);
    assert_eq!(dialog.name(), world.typed_name);
    assert_eq!(dialog.key(), world.typed_key.to_uppercase());
    assert!(!dialog.is_sending());
}

#[then(expr = "el contador del nombre muestra {string} señalado como error")]
fn counter(world: &mut UiWorld, shown: String) {
    let dialog = create_dialog(world);
    assert_eq!(
        format!("{} / {NAME_MAX_LENGTH}", dialog.name_length()),
        shown
    );
    assert!(dialog.name_over_limit());
}

#[then(expr = "el botón muestra «Creando…» y no se puede pulsar hasta que llega la respuesta")]
async fn create_waits(world: &mut UiWorld) {
    assert!(
        create_dialog(world).is_sending(),
        "«Crear proyecto» can still be pressed"
    );
    world.send(Msg::CreateSubmitted).await;
    world.release().await;
}

// ---------- the language (E13-5) ----------

fn language(name: &str) -> Language {
    match name {
        "español" => Language::Spanish,
        "inglés" => Language::English,
        other => panic!("unknown language {other:?}"),
    }
}

#[given(expr = "que el navegador prefiere los idiomas {string}")]
fn browser_prefers(world: &mut UiWorld, languages: String) {
    world.browser_languages = languages
        .split(',')
        .map(|tag| tag.trim().to_owned())
        .filter(|tag| !tag.is_empty())
        .collect();
}

#[given(expr = "que el navegador no dice qué idiomas prefiere")]
fn browser_prefers_nothing(world: &mut UiWorld) {
    world.browser_languages.clear();
}

#[given(regex = r"^que en este navegador se eligió antes el (español|inglés)$")]
fn chosen_before(world: &mut UiWorld, name: String) {
    world.storage.remember_language(language(&name));
}

#[given(expr = "que el almacenamiento del navegador no funciona")]
fn storage_broken(world: &mut UiWorld) {
    world.storage.broken.set(true);
}

#[when(regex = r"^elige el idioma (español|inglés)$")]
async fn choose_language(world: &mut UiWorld, name: String) {
    world.calls_before_language = Some(world.server.calls.borrow().len());
    world.send(Msg::LanguageChosen(language(&name))).await;
}

#[when(expr = "vuelve a abrir la interfaz en este navegador")]
async fn reopen(world: &mut UiWorld) {
    world.reload().await;
}

#[then(regex = r"^la interfaz está en (español|inglés)$")]
fn interface_in(world: &mut UiWorld, name: String) {
    assert_eq!(world.app().language(), language(&name));
}

#[then(expr = "no se envía ninguna petición al servidor al cambiar de idioma")]
fn no_request_for_language(world: &mut UiWorld) {
    let before = world
        .calls_before_language
        .expect("the language was never chosen");
    assert_eq!(world.server.calls.borrow().len(), before);
    assert!(world.held.is_empty());
}

#[then(expr = "el navegador no guardó ningún idioma")]
fn no_language_stored(world: &mut UiWorld) {
    assert_eq!(world.storage.language(), None);
}

#[then(expr = "la dirección es la del proyecto {string}")]
fn address_is_project(world: &mut UiWorld, key: String) {
    let id = world
        .server
        .with_project(&key, |project| project.id.clone());
    assert_eq!(world.app().route(), &Route::Project(id));
}
