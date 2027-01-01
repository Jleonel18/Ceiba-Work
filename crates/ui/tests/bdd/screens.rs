//! Step definitions of the screens that close S3 (D36): founding, signing
//! up, the one-time codes, «Mi cuenta», «Organización» and the members of a
//! project.

use ceiba_ui::gateway::{GatewayError, OrganizationRole, ProjectRole, SessionStatus};
use ceiba_ui::screens::account::{
    AccountPage, Loadable, PasswordField, PasswordNotice, SessionNotice,
};
use ceiba_ui::screens::entry::{EntryField, EntryForm, EntryKind, EntryNotice};
use ceiba_ui::screens::organization::{
    CopyTarget, MemberFilter, OrganizationDialog, OrganizationNotice, OrganizationPage,
    ResetCodeNotice, RoleRefusal,
};
use ceiba_ui::screens::project::{ProjectDialog, ProjectNotice, ProjectPage, ProjectView};
use ceiba_ui::{Msg, Route, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, DEFAULT_PASSWORD, FakeSession, account_of};

// ---------- reading the screen ----------

fn entry(world: &UiWorld) -> &EntryForm {
    match world.app().screen() {
        Screen::Entry(form) => form,
        other => panic!("expected an entry screen, got {other:?}"),
    }
}

pub(crate) fn account(world: &UiWorld) -> &AccountPage {
    match world.app().screen() {
        Screen::Account(page) => page,
        other => panic!("expected «Mi cuenta», got {other:?}"),
    }
}

pub(crate) fn organization(world: &UiWorld) -> &OrganizationPage {
    match world.app().screen() {
        Screen::Organization(page) => page,
        other => panic!("expected «Organización», got {other:?}"),
    }
}

fn project(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn table(step: &Step) -> Vec<Vec<String>> {
    step.table
        .as_ref()
        .expect("the step has no table")
        .rows
        .clone()
}

fn entry_field(label: &str) -> EntryField {
    match label {
        "Nombre de la organización" => EntryField::OrganizationName,
        "Código del equipo" => EntryField::TeamCode,
        "Código de un solo uso" => EntryField::ResetCode,
        "Nombre de usuario" => EntryField::Username,
        "Correo" => EntryField::Email,
        "Contraseña" | "Contraseña nueva" => EntryField::Password,
        other => panic!("unknown field {other:?}"),
    }
}

fn password_field(label: &str) -> PasswordField {
    match label {
        "Contraseña actual" => PasswordField::Current,
        "Contraseña nueva" => PasswordField::New,
        other => panic!("unknown field {other:?}"),
    }
}

pub(crate) fn project_role(text: &str) -> ProjectRole {
    match text.to_lowercase().as_str() {
        "admin" | "admin del proyecto" => ProjectRole::Admin,
        "miembro" => ProjectRole::Member,
        "solo lectura" => ProjectRole::ReadOnly,
        other => panic!("unknown role {other:?}"),
    }
}

fn organization_role(text: &str) -> OrganizationRole {
    match text {
        "owner" => OrganizationRole::Owner,
        "admin" => OrganizationRole::Admin,
        "miembro" => OrganizationRole::Member,
        other => panic!("unknown role {other:?}"),
    }
}

fn yes(text: &str) -> bool {
    match text {
        "sí" => true,
        "no" => false,
        other => panic!("expected «sí» or «no», got {other:?}"),
    }
}

/// Called by the shared step about a required field.
pub fn field_required(world: &UiWorld, label: &str) {
    match world.app().screen() {
        Screen::Entry(form) => assert_eq!(form.missing(), Some(entry_field(label))),
        Screen::Account(page) => assert_eq!(page.missing(), Some(password_field(label))),
        other => panic!("no form with the field {label:?} on {other:?}"),
    }
}

/// Called by the shared step about a closed dialog.
pub fn page_dialog_closed(world: &UiWorld) {
    match world.app().screen() {
        Screen::Organization(page) => assert!(page.dialog().is_none(), "a dialog is open"),
        Screen::Project(ProjectView::Loaded(page)) => {
            assert!(page.dialog().is_none(), "a dialog is open");
            assert!(
                page.board().removing().is_none(),
                "a column is being removed"
            );
        }
        _ => {}
    }
}

// ---------- the system ----------

#[given(expr = "un servidor sin organización")]
fn new_server(world: &mut UiWorld) {
    assert!(world.server.organizations.borrow().is_empty());
}

#[given(expr = "la organización {string} con el código del equipo {string}")]
fn organization_with_code(world: &mut UiWorld, name: String, code: String) {
    world.server.add_organization(&name);
    world.server.team_codes.borrow_mut().insert(name, code);
}

#[given(expr = "que {string} pertenece a {string} con el correo {string}")]
fn belongs_with_email(world: &mut UiWorld, username: String, organization: String, email: String) {
    world
        .server
        .add_account(&username, &organization, DEFAULT_PASSWORD);
    world
        .server
        .with_account(&username, |account| account.email = email);
}

#[given(expr = "que en {string} están estas personas:")]
fn these_people(world: &mut UiWorld, organization: String, step: &Step) {
    let rows = table(step);
    let header = &rows[0];
    let column = |name: &str| header.iter().position(|cell| cell == name);
    let (email, expelled) = (column("correo"), column("expulsado"));
    for row in &rows[1..] {
        world
            .server
            .add_account(&row[0], &organization, DEFAULT_PASSWORD);
        world.server.with_account(&row[0], |account| {
            account.role = organization_role(&row[1]);
            if let Some(email) = email {
                account.email = row[email].clone();
            }
            if let Some(expelled) = expelled {
                account
                    .organizations
                    .insert(organization.clone(), yes(&row[expelled]));
            }
        });
    }
}

#[given(
    regex = r#"^que en "([^"]*)" existe el proyecto "([^"]*)" · "([^"]*)" con estos miembros:$"#
)]
fn project_with_members(
    world: &mut UiWorld,
    organization: String,
    key: String,
    name: String,
    step: &Step,
) {
    let id = world.server.add_project(&organization, &key, &name);
    for row in &table(step)[1..] {
        world.server.with_project_id(&id, |found| {
            found.members.insert(row[0].clone(), project_role(&row[1]));
        });
    }
}

#[given(expr = "que el proyecto {string} tiene el código {string}")]
fn project_code(world: &mut UiWorld, key: String, code: String) {
    world
        .server
        .with_project(&key, |found| found.code = Some(code));
}

#[given(regex = r#"^que "([^"]*)" está en el proyecto "([^"]*)" con el papel «(.+)»$"#)]
fn in_project(world: &mut UiWorld, username: String, key: String, role: String) {
    world.server.with_project(&key, |found| {
        found.members.insert(username, project_role(&role));
    });
}

#[given(regex = r#"^que "([^"]*)" y "([^"]*)" ya están en el proyecto "([^"]*)"$"#)]
fn both_in_project(world: &mut UiWorld, first: String, second: String, key: String) {
    world.server.with_project(&key, |found| {
        found.members.insert(first, ProjectRole::Member);
        found.members.insert(second, ProjectRole::Member);
    });
}

#[given(expr = "que un admin dio a {string} el código de un solo uso {string}")]
fn reset_code_given(world: &mut UiWorld, username: String, code: String) {
    world.server.reset_codes.borrow_mut().insert(code, username);
}

#[given(expr = "que el próximo código de un solo uso es {string}")]
fn next_reset_code(world: &mut UiWorld, code: String) {
    *world.server.next_reset_code.borrow_mut() = Some(code);
}

#[given(expr = "que el próximo código del equipo es {string}")]
fn next_team_code(world: &mut UiWorld, code: String) {
    *world.server.next_team_code.borrow_mut() = Some(code);
}

#[given(expr = "que el próximo código del proyecto es {string}")]
fn next_project_code(world: &mut UiWorld, code: String) {
    *world.server.next_project_code.borrow_mut() = Some(code);
}

#[given(
    regex = r#"^que el servidor responde a (fundar la organización|usar el código|cambiar la contraseña|expulsar|generar el código|regenerar el código|cambiar el papel) con el error "([a-z_]+)"$"#
)]
fn call_fails(world: &mut UiWorld, call: String, code: String) {
    let call = match call.as_str() {
        "fundar la organización" => Call::Found,
        "usar el código" => Call::CompleteReset,
        "cambiar la contraseña" => Call::ChangePassword,
        "expulsar" => Call::Expel,
        "generar el código" => Call::IssueResetCode,
        "regenerar el código" => Call::RegenerateTeamCode,
        "cambiar el papel" => Call::ChangeProjectRole,
        other => panic!("unknown call {other:?}"),
    };
    world.server.fail_next(call, crate::support::refusal(code));
}

#[given(regex = r"^que el servidor falla una vez al dar (las sesiones|los miembros)$")]
#[when(regex = r"^que el servidor falla una vez al dar (las sesiones|los miembros)$")]
fn load_fails(world: &mut UiWorld, what: String) {
    let call = match what.as_str() {
        "las sesiones" => Call::ListSessions,
        _ => Call::ListMembers,
    };
    world.server.fail_next(call, GatewayError::Unreachable);
}

#[given(expr = "que el navegador es {string}")]
fn browser_is(world: &mut UiWorld, device: String) {
    world.device = Some(device);
}

#[given(expr = "que {string} tiene estas sesiones:")]
fn these_sessions(world: &mut UiWorld, username: String, step: &Step) {
    for row in &table(step)[1..] {
        let id = world.server.new_id();
        let status = match row[1].as_str() {
            "activa" => SessionStatus::Active,
            "vencida" => SessionStatus::Expired,
            "cerrada" => SessionStatus::Revoked,
            other => panic!("unknown status {other:?}"),
        };
        world.server.sessions.borrow_mut().push(FakeSession {
            id: id.clone(),
            username: username.clone(),
            device: Some(row[0].clone()),
            status,
        });
        if yes(&row[2]) {
            *world.server.session.borrow_mut() = Some(username.clone());
            *world.server.browser_session.borrow_mut() = Some(id);
        }
    }
}

// ---------- going somewhere ----------

#[when(expr = "abre la pantalla para fundar la organización")]
async fn open_setup(world: &mut UiWorld) {
    world.go(Route::Setup).await;
}

#[when(expr = "abre la pantalla de registro")]
async fn open_register(world: &mut UiWorld) {
    world.go(Route::Register).await;
}

#[when(expr = "abre la pantalla para usar un código de un solo uso")]
async fn open_password_reset(world: &mut UiWorld) {
    world.go(Route::PasswordReset).await;
}

#[when(expr = "abre Mi cuenta")]
#[when(expr = "elige «Mi cuenta»")]
async fn open_account(world: &mut UiWorld) {
    world.go(Route::Account).await;
}

#[when(expr = "abre la pestaña Organización")]
#[when(expr = "pulsa la pestaña «Organización»")]
async fn open_organization(world: &mut UiWorld) {
    world.go(Route::Organization).await;
}

#[when(expr = "abre el proyecto {string}")]
async fn open_project(world: &mut UiWorld, key: String) {
    let id = world.server.with_project(&key, |found| found.id.clone());
    world.go(Route::Project(id)).await;
}

#[when(expr = "sigue el enlace «Registrarme con el código del equipo»")]
async fn follow_register(world: &mut UiWorld) {
    world.send(Msg::Navigate(Route::Register)).await;
}

#[when(expr = "sigue el enlace «Usar un código»")]
async fn follow_reset(world: &mut UiWorld) {
    world.send(Msg::Navigate(Route::PasswordReset)).await;
}

#[when(expr = "vuelve a iniciar sesión")]
async fn back_to_login(world: &mut UiWorld) {
    world.send(Msg::Navigate(Route::Login)).await;
}

// ---------- entry forms (E1-1, E1-2, E1-6) ----------

async fn type_entry(world: &mut UiWorld, values: &[(EntryField, String)]) {
    world.typed_entry = values.to_vec();
    for (field, value) in values {
        world.send(Msg::EntryChanged(*field, value.clone())).await;
    }
}

#[when(
    expr = "escribe la organización {string}, el nombre de usuario {string}, el correo {string} y la contraseña {string}"
)]
async fn write_setup(
    world: &mut UiWorld,
    organization: String,
    username: String,
    email: String,
    password: String,
) {
    type_entry(
        world,
        &[
            (EntryField::OrganizationName, organization),
            (EntryField::Username, username),
            (EntryField::Email, email),
            (EntryField::Password, password),
        ],
    )
    .await;
}

#[when(
    expr = "escribe el código del equipo {string}, el nombre de usuario {string}, el correo {string} y la contraseña {string}"
)]
async fn write_register(
    world: &mut UiWorld,
    code: String,
    username: String,
    email: String,
    password: String,
) {
    type_entry(
        world,
        &[
            (EntryField::TeamCode, code),
            (EntryField::Username, username),
            (EntryField::Email, email),
            (EntryField::Password, password),
        ],
    )
    .await;
}

#[when(expr = "escribe el código {string} y la contraseña nueva {string}")]
async fn write_reset(world: &mut UiWorld, code: String, password: String) {
    type_entry(
        world,
        &[
            (EntryField::ResetCode, code),
            (EntryField::Password, password),
        ],
    )
    .await;
}

#[when(expr = "pulsa «Crear la organización»")]
#[when(expr = "pulsa «Crear mi cuenta»")]
#[when(expr = "pulsa «Guardar la contraseña»")]
async fn submit_entry(world: &mut UiWorld) {
    world.send(Msg::EntrySubmitted).await;
}

#[then(expr = "ve la pantalla para fundar la organización")]
fn sees_setup(world: &mut UiWorld) {
    assert_eq!(entry(world).kind(), EntryKind::Setup);
    assert_eq!(world.app().route(), &Route::Setup);
}

#[then(expr = "ve la pantalla de registro")]
fn sees_register(world: &mut UiWorld) {
    assert_eq!(entry(world).kind(), EntryKind::Register);
}

#[then(expr = "ve la pantalla para usar un código de un solo uso")]
fn sees_reset(world: &mut UiWorld) {
    assert_eq!(entry(world).kind(), EntryKind::PasswordReset);
}

#[then(regex = r#"^"([^"]*)" es (owner|miembro) de "([^"]*)" en el servidor$"#)]
fn is_in_organization(world: &mut UiWorld, username: String, role: String, organization: String) {
    world.server.with_account(&username, |account| {
        assert_eq!(account.role, organization_role(&role));
        assert_eq!(account.organizations.get(&organization), Some(&false));
    });
}

#[then(expr = "el formulario está enviándose")]
fn entry_sending(world: &mut UiWorld) {
    assert!(entry(world).is_sending());
}

#[then(expr = "se envía una sola petición para fundar la organización")]
async fn one_found(world: &mut UiWorld) {
    world.release().await;
    assert_eq!(world.server.count(Call::Found), 1);
}

#[then(
    regex = r"^no se envía ninguna petición (de registro|para fundar la organización|para usar el código|para cambiar la contraseña|para expulsar|para generar un código|para regenerar el código del equipo|para ver el código del equipo|para ver el código del proyecto)$"
)]
fn no_request(world: &mut UiWorld, what: String) {
    let call = match what.as_str() {
        "de registro" => Call::Register,
        "para fundar la organización" => Call::Found,
        "para usar el código" => Call::CompleteReset,
        "para cambiar la contraseña" => Call::ChangePassword,
        "para expulsar" => Call::Expel,
        "para generar un código" => Call::IssueResetCode,
        "para regenerar el código del equipo" => Call::RegenerateTeamCode,
        "para ver el código del equipo" => Call::TeamCode,
        _ => Call::ProjectCode,
    };
    assert_eq!(world.server.count(call), 0, "{call:?} was sent");
}

#[then(regex = r#"^el campo «(.+)» muestra el error "([a-z_]+)"$"#)]
fn field_shows_error(world: &mut UiWorld, label: String, code: String) {
    match world.app().screen() {
        Screen::Entry(form) => assert_eq!(form.error(entry_field(&label)), Some(code.as_str())),
        Screen::Account(page) => {
            assert_eq!(page.error(password_field(&label)), Some(code.as_str()));
        }
        other => panic!("no form with the field {label:?} on {other:?}"),
    }
}

#[then(expr = "lo escrito sigue en el formulario")]
fn typed_kept(world: &mut UiWorld) {
    let form = entry(world);
    for (field, value) in &world.typed_entry {
        assert_eq!(form.value(*field), value, "{field:?} changed");
    }
}

#[then(
    regex = r"^ve el aviso de que (el servidor ya tiene organización|el código del equipo no es correcto|el código no vale)$"
)]
fn entry_notice(world: &mut UiWorld, which: String) {
    let expected = match which.as_str() {
        "el servidor ya tiene organización" => EntryNotice::AlreadyFounded,
        "el código del equipo no es correcto" => EntryNotice::WrongTeamCode,
        _ => EntryNotice::InvalidResetCode,
    };
    assert_eq!(entry(world).notice(), Some(expected));
}

#[then(expr = "ve que la contraseña cambió")]
fn reset_done(world: &mut UiWorld) {
    assert!(entry(world).is_done());
}

#[then(expr = "se envió el código {string}, sin espacios")]
fn sent_code(world: &mut UiWorld, code: String) {
    assert_eq!(
        world.server.sent_reset_code.borrow().as_deref(),
        Some(code.as_str())
    );
}

// ---------- the person's menu and «Mi cuenta» (E1-3, E1-4) ----------

#[when(expr = "abre el menú de la persona")]
async fn open_menu(world: &mut UiWorld) {
    // The menu is the view's (D34): only its organizations are read (E18-3).
    world.send(Msg::PersonMenuOpened).await;
}

#[when(expr = "elige «Cerrar sesión»")]
async fn log_out(world: &mut UiWorld) {
    world.send(Msg::LogOutPressed).await;
}

#[given(expr = "que el servidor no puede cerrar la sesión")]
fn log_out_fails(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::LogOut, GatewayError::Unreachable);
}

#[then(expr = "ve el aviso de que no se pudo cerrar la sesión")]
fn sign_out_failed(world: &mut UiWorld) {
    assert!(world.app().sign_out_failed());
    assert!(world.app().session().is_some());
}

#[then(expr = "su sesión ya no vale en el servidor")]
fn session_gone(world: &mut UiWorld) {
    assert!(world.server.session.borrow().is_none());
    assert_eq!(world.server.count(Call::LogOut), 1);
}

#[then(expr = "ve Mi cuenta de {string}")]
#[then(expr = "ve las sesiones de {string}")]
fn sees_account(world: &mut UiWorld, username: String) {
    assert!(matches!(account(world).sessions(), Loadable::Loaded(_)));
    let session = world.app().session().expect("no session");
    assert_eq!(session.username, username);
}

#[then(expr = "sigue en Mi cuenta")]
fn still_account(world: &mut UiWorld) {
    account(world);
}

#[then(expr = "ve estas sesiones:")]
fn sees_sessions(world: &mut UiWorld, step: &Step) {
    let sessions = account(world)
        .sessions()
        .loaded()
        .expect("the sessions are not loaded");
    let shown: Vec<Vec<String>> = sessions
        .iter()
        .map(|session| {
            let status = match session.status {
                SessionStatus::Active => "activa",
                SessionStatus::Expired => "vencida",
                SessionStatus::Revoked => "cerrada",
            };
            let closable = session.status == SessionStatus::Active && !session.current;
            vec![
                session.device.clone().unwrap_or_default(),
                status.to_owned(),
                if session.current { "sí" } else { "no" }.to_owned(),
                if closable { "sí" } else { "no" }.to_owned(),
            ]
        })
        .collect();
    assert_eq!(shown, table(step)[1..].to_vec());
}

fn session_id(world: &UiWorld, device: &str) -> ceiba_ui::gateway::SessionId {
    account(world)
        .sessions()
        .loaded()
        .and_then(|sessions| {
            sessions
                .iter()
                .find(|session| session.device.as_deref() == Some(device))
        })
        .map(|session| session.id.clone())
        .unwrap_or_else(|| panic!("no session {device:?}"))
}

#[when(expr = "pulsa «Cerrar» en la sesión {string}")]
async fn close_session(world: &mut UiWorld, device: String) {
    let id = session_id(world, &device);
    world.send(Msg::CloseSessionPressed(id)).await;
}

#[then(expr = "ve el aviso de que se cerró la sesión {string}")]
fn session_closed_notice(world: &mut UiWorld, device: String) {
    assert_eq!(
        account(world).session_notice(),
        Some(&SessionNotice::Closed(Some(device)))
    );
}

#[then(regex = r#"^la sesión "([^"]*)" aparece (cerrada|activa)$"#)]
fn session_appears(world: &mut UiWorld, device: String, status: String) {
    let sessions = account(world)
        .sessions()
        .loaded()
        .expect("the sessions are not loaded");
    let session = sessions
        .iter()
        .find(|session| session.device.as_deref() == Some(device.as_str()))
        .unwrap_or_else(|| panic!("no session {device:?}"));
    let expected = if status == "activa" {
        SessionStatus::Active
    } else {
        SessionStatus::Revoked
    };
    assert_eq!(session.status, expected);
}

#[then(expr = "la sesión nueva se llama {string}")]
fn new_session_named(world: &mut UiWorld, device: String) {
    let sessions = world.server.sessions.borrow();
    let last = sessions.last().expect("no session was opened");
    assert_eq!(last.device.as_deref(), Some(device.as_str()));
}

#[then(expr = "ve el aviso de que no se pudieron cargar las sesiones")]
fn sessions_failed(world: &mut UiWorld) {
    assert_eq!(account(world).sessions(), &Loadable::Failed);
}

#[when(expr = "escribe la contraseña actual {string} y la nueva {string}")]
async fn write_passwords(world: &mut UiWorld, current: String, new: String) {
    world
        .send(Msg::PasswordTyped(PasswordField::Current, current))
        .await;
    world
        .send(Msg::PasswordTyped(PasswordField::New, new))
        .await;
}

#[when(expr = "pulsa «Cambiar la contraseña»")]
async fn change_password(world: &mut UiWorld) {
    world.send(Msg::ChangePasswordPressed).await;
}

#[then(expr = "ve el aviso de que la contraseña cambió")]
fn password_changed(world: &mut UiWorld) {
    assert_eq!(
        account(world).password_notice(),
        Some(PasswordNotice::Changed)
    );
}

#[then(expr = "ve el aviso de que hay demasiados intentos y tiene que esperar")]
fn too_many_password_attempts(world: &mut UiWorld) {
    assert_eq!(
        account(world).password_notice(),
        Some(PasswordNotice::TooManyAttempts)
    );
}

#[then(expr = "los campos de contraseña quedan vacíos")]
fn passwords_empty(world: &mut UiWorld) {
    let page = account(world);
    assert!(page.current_password().is_empty() && page.new_password().is_empty());
}

// ---------- «Organización» (E1-5 to E1-8) ----------

#[then(expr = "ve los miembros de {string}")]
fn sees_members(world: &mut UiWorld, name: String) {
    assert!(matches!(organization(world).members(), Loadable::Loaded(_)));
    let session = world.app().session().expect("no session");
    assert_eq!(session.organization.name, name);
}

#[then(expr = "ve estos miembros:")]
fn sees_these_members(world: &mut UiWorld, step: &Step) {
    let shown: Vec<Vec<String>> = organization(world)
        .visible()
        .into_iter()
        .map(|member| {
            let role = match member.role {
                OrganizationRole::Owner => "owner",
                OrganizationRole::Admin => "admin",
                OrganizationRole::Member => "miembro",
            };
            vec![
                member.username.clone(),
                role.to_owned(),
                member.email.clone().unwrap_or_default(),
                if member.expelled {
                    "expulsado"
                } else {
                    "activo"
                }
                .to_owned(),
            ]
        })
        .collect();
    assert_eq!(shown, table(step)[1..].to_vec());
}

#[then(expr = "la fila de {string} está marcada como la suya")]
fn own_row(world: &mut UiWorld, username: String) {
    assert_eq!(organization(world).me(), username);
}

#[then(expr = "no ve el código del equipo")]
fn no_team_code(world: &mut UiWorld) {
    let page = organization(world);
    assert!(!page.manages() && page.team_code().is_none());
}

#[then(expr = "no ve el filtro por estado")]
fn no_filter(world: &mut UiWorld) {
    assert!(!organization(world).manages());
}

#[then(expr = "ve el correo de cada persona activa")]
fn every_email(world: &mut UiWorld) {
    let page = organization(world);
    assert!(page.visible().iter().all(|member| member.email.is_some()));
}

#[then(expr = "ve el filtro por estado con {int} activos y {int} expulsado")]
fn filter_counts(world: &mut UiWorld, active: usize, expelled: usize) {
    let page = organization(world);
    assert!(page.manages());
    let counts = [MemberFilter::Active, MemberFilter::Expelled].map(|one| page.count(one));
    assert_eq!(counts, [active, expelled]);
}

#[when(regex = r"^elige el filtro de estado «(Activos|Expulsados|Salieron)»$")]
async fn choose_member_filter(world: &mut UiWorld, which: String) {
    let filter = match which.as_str() {
        "Activos" => MemberFilter::Active,
        "Expulsados" => MemberFilter::Expelled,
        _ => MemberFilter::Left,
    };
    world.send(Msg::MemberFilterChosen(filter)).await;
}

#[then(expr = "ve el aviso de que no se pudieron cargar los miembros")]
fn members_failed(world: &mut UiWorld) {
    assert_eq!(organization(world).members(), &Loadable::Failed);
}

pub(crate) fn member_row<'a>(
    page: &'a OrganizationPage,
    username: &str,
) -> &'a ceiba_ui::gateway::OrganizationMember {
    page.members()
        .loaded()
        .and_then(|members| members.iter().find(|member| member.username == username))
        .unwrap_or_else(|| panic!("no row for {username:?}"))
}

#[then(regex = r#"^la fila de "([^"]*)" (no )?tiene acciones$"#)]
fn row_actions(world: &mut UiWorld, username: String, not: String) {
    let page = organization(world);
    assert_eq!(
        page.has_actions(member_row(page, &username)),
        not.is_empty()
    );
}

#[then(expr = "ninguna fila tiene acciones")]
fn no_row_actions(world: &mut UiWorld) {
    let page = organization(world);
    assert!(
        page.visible()
            .iter()
            .all(|member| !page.has_actions(member))
    );
}

#[when(regex = r#"^elige «(Expulsar|Código de un solo uso)» en la fila de "([^"]*)"$"#)]
async fn row_action(world: &mut UiWorld, action: String, username: String) {
    {
        let page = organization(world);
        assert!(
            page.has_actions(member_row(page, &username)),
            "the row has no actions"
        );
    }
    let msg = if action == "Expulsar" {
        Msg::ExpelPressed(username)
    } else {
        Msg::ResetCodePressed(username)
    };
    world.send(msg).await;
}

#[when(expr = "confirma la expulsión")]
#[when(expr = "confirma quitarlo")]
#[when(expr = "confirma regenerar el código")]
#[when(expr = "pulsa «Generar código»")]
#[when(expr = "pulsa «Listo»")]
#[when(expr = "pulsa «Añadir»")]
async fn confirm(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[then(expr = "ve el modal para expulsar a {string}")]
fn expel_dialog(world: &mut UiWorld, username: String) {
    match organization(world).dialog() {
        Some(OrganizationDialog::Expel { username: who, .. }) => assert_eq!(who, &username),
        other => panic!("expected the dialog to expel, got {other:?}"),
    }
}

#[then(regex = r#"^"([^"]*)" (no aparece|sigue) entre los activos$"#)]
fn among_active(world: &mut UiWorld, username: String, how: String) {
    let page = organization(world);
    assert_eq!(page.filter(), MemberFilter::Active);
    let there = page
        .visible()
        .iter()
        .any(|member| member.username == username);
    assert_eq!(there, how == "sigue");
}

#[then(regex = r#"^ve a "([^"]*)" entre los (activos|expulsados)$"#)]
fn sees_among(world: &mut UiWorld, username: String, which: String) {
    let page = organization(world);
    let filter = if which == "activos" {
        MemberFilter::Active
    } else {
        MemberFilter::Expelled
    };
    assert_eq!(page.filter(), filter);
    assert!(
        page.visible()
            .iter()
            .any(|member| member.username == username)
    );
}

#[then(regex = r#"^"([^"]*)" (no )?está expulsado de "([^"]*)" en el servidor$"#)]
fn expelled_on_server(world: &mut UiWorld, username: String, not: String, name: String) {
    world.server.with_account(&username, |account| {
        assert_eq!(account.organizations.get(&name), Some(&not.is_empty()));
    });
}

#[when(expr = "pulsa «Readmitir» en la fila de {string}")]
async fn readmit(world: &mut UiWorld, username: String) {
    world.send(Msg::ReadmitPressed(username)).await;
}

#[then(expr = "ve el aviso de que {string} vuelve a ser miembro")]
fn readmitted(world: &mut UiWorld, username: String) {
    assert_eq!(
        organization(world).notice(),
        Some(&OrganizationNotice::Readmitted(username))
    );
}

#[then(expr = "ve el aviso de que alguien lo cambió mientras tanto")]
fn changed_meanwhile(world: &mut UiWorld) {
    match world.app().screen() {
        Screen::Organization(page) => {
            assert_eq!(page.notice(), Some(&OrganizationNotice::ChangedMeanwhile));
        }
        Screen::Project(ProjectView::Loaded(page)) => {
            assert_eq!(page.notice(), Some(&ProjectNotice::ChangedMeanwhile));
        }
        other => panic!("no notice on {other:?}"),
    }
}

#[then(expr = "los miembros se vuelven a cargar")]
fn members_reloaded(world: &mut UiWorld) {
    assert!(world.server.count(Call::ListMembers) >= 2);
    assert!(matches!(organization(world).members(), Loadable::Loaded(_)));
}

#[then(expr = "ve el modal para generar un código para {string}")]
fn reset_code_dialog(world: &mut UiWorld, username: String) {
    match organization(world).dialog() {
        Some(OrganizationDialog::ResetCode {
            username: who,
            issued: None,
            ..
        }) => assert_eq!(who, &username),
        other => panic!("expected the dialog to generate a code, got {other:?}"),
    }
}

#[then(expr = "ve el código de un solo uso {string} con su vencimiento")]
fn sees_reset_code(world: &mut UiWorld, code: String) {
    match organization(world).dialog() {
        Some(OrganizationDialog::ResetCode {
            issued: Some(issued),
            ..
        }) => {
            assert_eq!(issued.code, code);
            assert!(!issued.expires_at.is_empty());
        }
        other => panic!("expected the code shown, got {other:?}"),
    }
}

#[then(expr = "ya no ve el código de un solo uso")]
#[then(expr = "no ve ningún código de un solo uso")]
fn no_reset_code(world: &mut UiWorld) {
    let shown = matches!(
        organization(world).dialog(),
        Some(OrganizationDialog::ResetCode {
            issued: Some(_),
            ..
        })
    );
    assert!(!shown, "a one-time code is shown");
}

#[then(expr = "ve dentro del modal el aviso de que {string} pertenece a otra organización")]
fn other_organization(world: &mut UiWorld, username: String) {
    match organization(world).dialog() {
        Some(OrganizationDialog::ResetCode {
            username: who,
            notice,
            ..
        }) => {
            assert_eq!(who, &username);
            assert_eq!(*notice, Some(ResetCodeNotice::OtherOrganization));
        }
        other => panic!("expected the dialog to generate a code, got {other:?}"),
    }
}

#[when(expr = "pulsa «Copiar código»")]
async fn copy_reset_code(world: &mut UiWorld) {
    world.send(Msg::CopyPressed(CopyTarget::ResetCode)).await;
}

#[when(regex = r"^pulsa «Copiar» en el código del (equipo|proyecto)$")]
async fn copy_code(world: &mut UiWorld, which: String) {
    let target = if which == "equipo" {
        CopyTarget::TeamCode
    } else {
        CopyTarget::ProjectCode
    };
    world.send(Msg::CopyPressed(target)).await;
}

#[then(expr = "el portapapeles tiene {string}")]
fn clipboard_has(world: &mut UiWorld, text: String) {
    assert_eq!(
        world.clipboard.text.borrow().as_deref(),
        Some(text.as_str())
    );
}

#[then(expr = "ve el código del equipo {string}")]
fn sees_team_code(world: &mut UiWorld, code: String) {
    assert_eq!(organization(world).team_code(), Some(code.as_str()));
}

#[then(expr = "ve que el código se copió")]
fn code_copied(world: &mut UiWorld) {
    assert_eq!(organization(world).copied(), Some(CopyTarget::TeamCode));
}

#[when(regex = r"^pulsa «Regenerar» en el código del (equipo|proyecto)$")]
async fn regenerate(world: &mut UiWorld, which: String) {
    let msg = if which == "equipo" {
        Msg::RegenerateTeamCodePressed
    } else {
        Msg::RegenerateProjectCodePressed
    };
    world.send(msg).await;
}

#[then(regex = r"^ve el modal para regenerar el código del (equipo|proyecto)$")]
fn regenerate_dialog(world: &mut UiWorld, which: String) {
    if which == "equipo" {
        assert!(matches!(
            organization(world).dialog(),
            Some(OrganizationDialog::RegenerateTeamCode { .. })
        ));
    } else {
        assert!(matches!(
            project(world).dialog(),
            Some(ProjectDialog::RegenerateCode { .. })
        ));
    }
}

// ---------- the members of a project (E3-1, E3-2, E3-5) ----------

fn project_members(world: &UiWorld) -> Vec<(String, ProjectRole)> {
    project(world)
        .members()
        .loaded()
        .expect("the members are not loaded")
        .iter()
        .map(|member| (member.username.clone(), member.role))
        .collect()
}

#[then(expr = "ve estos miembros del proyecto:")]
fn sees_project_members(world: &mut UiWorld, step: &Step) {
    let expected: Vec<(String, ProjectRole)> = table(step)[1..]
        .iter()
        .map(|row| (row[0].clone(), project_role(&row[1])))
        .collect();
    assert_eq!(project_members(world), expected);
}

#[then(expr = "no puede cambiar papeles ni quitar a nadie")]
#[then(expr = "no ve el botón «Añadir miembro»")]
fn cannot_manage(world: &mut UiWorld) {
    assert!(!project(world).manages());
}

#[when(expr = "pulsa «Añadir miembro»")]
async fn add_member(world: &mut UiWorld) {
    world.send(Msg::AddMemberPressed).await;
}

fn add_dialog(world: &UiWorld) -> (Vec<String>, ProjectRole) {
    match project(world).dialog() {
        Some(ProjectDialog::Add {
            candidates, role, ..
        }) => (
            candidates
                .iter()
                .map(|candidate| candidate.username.clone())
                .collect(),
            *role,
        ),
        other => panic!("expected the dialog to add, got {other:?}"),
    }
}

#[then(expr = "puede elegir entre {string} y {string}")]
fn can_choose(world: &mut UiWorld, first: String, second: String) {
    assert_eq!(add_dialog(world).0, vec![first, second]);
}

#[then(expr = "el papel elegido es «Miembro»")]
fn member_chosen(world: &mut UiWorld) {
    assert_eq!(add_dialog(world).1, ProjectRole::Member);
}

#[then(expr = "ve dentro del modal el aviso de que ya están todos")]
fn everyone_in(world: &mut UiWorld) {
    assert!(add_dialog(world).0.is_empty());
}

#[when(regex = r#"^elige a "([^"]*)" con el papel «(.+)»$"#)]
async fn choose_candidate(world: &mut UiWorld, username: String, role: String) {
    world
        .send(Msg::CandidateChosen(account_of(&username)))
        .await;
    world
        .send(Msg::NewMemberRoleChosen(project_role(&role)))
        .await;
}

#[then(regex = r#"^ve a "([^"]*)" en el proyecto con el papel «(.+)»$"#)]
fn sees_in_project(world: &mut UiWorld, username: String, role: String) {
    let members = project_members(world);
    assert!(
        members.contains(&(username.clone(), project_role(&role))),
        "{username} is not {role}: {members:?}"
    );
}

#[when(regex = r#"^pulsa «(Quitar|Salir)» en la fila de "([^"]*)"$"#)]
async fn remove_member(world: &mut UiWorld, _which: String, username: String) {
    world
        .send(Msg::RemoveMemberPressed(account_of(&username)))
        .await;
}

#[then(expr = "ve el modal para quitar a {string} del proyecto")]
fn remove_dialog(world: &mut UiWorld, username: String) {
    match project(world).dialog() {
        Some(ProjectDialog::Remove { username: who, .. }) => assert_eq!(who, &username),
        other => panic!("expected the dialog to remove, got {other:?}"),
    }
}

#[then(expr = "ve el aviso de que quitó a {string} del proyecto")]
fn removed_notice(world: &mut UiWorld, username: String) {
    assert_eq!(
        project(world).notice(),
        Some(&ProjectNotice::Removed(username))
    );
}

#[then(regex = r#"^"([^"]*)" (no aparece|sigue) en el proyecto$"#)]
fn in_project_list(world: &mut UiWorld, username: String, how: String) {
    let there = project_members(world)
        .iter()
        .any(|(member, _)| *member == username);
    assert_eq!(there, how == "sigue");
}

#[then(expr = "ve el aviso de que el proyecto necesita al menos un admin")]
fn last_admin(world: &mut UiWorld) {
    assert_eq!(project(world).notice(), Some(&ProjectNotice::LastAdmin));
}

#[then(expr = "no ve el proyecto {string} en su lista")]
fn not_in_list(world: &mut UiWorld, key: String) {
    let Screen::Projects(list) = world.app().screen() else {
        panic!("expected «Mis proyectos»");
    };
    assert!(list.visible().iter().all(|project| project.key != key));
}

#[when(regex = r#"^cambia el papel de "([^"]*)" a «(.+)»$"#)]
async fn change_role(world: &mut UiWorld, username: String, role: String) {
    world
        .send(Msg::RoleChosen(account_of(&username), project_role(&role)))
        .await;
}

#[then(regex = r#"^"([^"]*)" tiene el papel «(.+)» en el servidor$"#)]
fn role_on_server(world: &mut UiWorld, username: String, role: String) {
    let key = project(world).project().key.clone();
    world.server.with_project(&key, |found| {
        assert_eq!(found.members.get(&username), Some(&project_role(&role)));
    });
}

#[then(expr = "ve el código del proyecto {string}")]
fn sees_project_code(world: &mut UiWorld, code: String) {
    assert_eq!(project(world).code(), Some(code.as_str()));
}

#[then(expr = "no ve el código del proyecto")]
fn no_project_code(world: &mut UiWorld) {
    let page = project(world);
    assert!(!page.manages() && page.code().is_none());
}

#[when(expr = "llega la respuesta")]
async fn answer_arrives(world: &mut UiWorld) {
    world.release().await;
}

#[then(expr = "ve el aviso de que algo salió mal")]
fn unexpected_notice(world: &mut UiWorld) {
    let notice = organization(world).notice();
    assert!(
        matches!(notice, Some(OrganizationNotice::Failed(_))),
        "expected a failure, got {notice:?}"
    );
}

#[then(expr = "se envía una sola petición para cerrar la sesión")]
fn one_log_out(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::LogOut), 1);
}

#[given(expr = "que el servidor falla una vez al decir si tiene organización")]
fn server_status_fails(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::Server, GatewayError::Unreachable);
}

#[given(expr = "que la respuesta a cambiar el papel se pierde")]
fn role_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::ChangeProjectRole);
}

#[then(expr = "ve el aviso de que algo salió mal en el proyecto")]
fn project_unexpected(world: &mut UiWorld) {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => {
            assert!(
                matches!(page.notice(), Some(ProjectNotice::Failed(_))),
                "expected a failure, got {:?}",
                page.notice()
            );
        }
        other => panic!("no project on {other:?}"),
    }
}

#[then(expr = "ya no gestiona los miembros del proyecto")]
fn no_longer_manages(world: &mut UiWorld) {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => assert!(!page.manages()),
        other => panic!("no project on {other:?}"),
    }
}

#[when(expr = "la próxima vez que pida el proyecto el servidor falla")]
fn opening_fails_once(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::OpenProject, GatewayError::Unreachable);
}

// ---------- appointing and removing admins (E18-4) ----------

fn role_asked(action: &str) -> OrganizationRole {
    match action {
        "Nombrar admin" => OrganizationRole::Admin,
        _ => OrganizationRole::Member,
    }
}

fn offers(world: &mut UiWorld, username: &str) -> Option<OrganizationRole> {
    let page = organization(world);
    page.role_offer(member_row(page, username))
}

#[then(
    regex = r#"^la fila de "([^"]*)" ofrece «(Nombrar admin|Quitar como admin|Dejar de ser admin)»$"#
)]
fn row_offers(world: &mut UiWorld, username: String, action: String) {
    let own = action == "Dejar de ser admin";
    assert_eq!(organization(world).me() == username, own);
    assert_eq!(offers(world, &username), Some(role_asked(&action)));
}

#[then(expr = "la fila de {string} no ofrece cambiar el papel")]
fn row_offers_nothing(world: &mut UiWorld, username: String) {
    assert_eq!(offers(world, &username), None);
}

#[then(expr = "ninguna fila ofrece cambiar el papel")]
fn no_row_offers(world: &mut UiWorld) {
    let page = organization(world);
    assert!(
        page.visible()
            .iter()
            .all(|member| page.role_offer(member).is_none())
    );
}

#[when(
    regex = r#"^elige «(Nombrar admin|Quitar como admin|Dejar de ser admin)» en la fila de "([^"]*)"$"#
)]
async fn choose_role(world: &mut UiWorld, action: String, username: String) {
    assert_eq!(offers(world, &username), Some(role_asked(&action)));
    world
        .send(Msg::OrganizationRolePressed(username, role_asked(&action)))
        .await;
}

#[then(
    regex = r#"^ve el modal para «(Nombrar admin|Quitar como admin|Dejar de ser admin)» a "([^"]*)"$"#
)]
fn role_dialog(world: &mut UiWorld, action: String, username: String) {
    match organization(world).dialog() {
        Some(OrganizationDialog::ChangeRole {
            username: who,
            role,
            ..
        }) => assert_eq!((who, *role), (&username, role_asked(&action))),
        other => panic!("expected the dialog to change a role, got {other:?}"),
    }
}

#[when(expr = "confirma el cambio de papel")]
async fn confirm_role(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[then(regex = r#"^ve el aviso de que "([^"]*)" (ya|ya no) es admin$"#)]
fn role_notice(world: &mut UiWorld, username: String, how: String) {
    let role = if how == "ya" {
        OrganizationRole::Admin
    } else {
        OrganizationRole::Member
    };
    assert_eq!(
        organization(world).notice(),
        Some(&OrganizationNotice::RoleChanged { username, role })
    );
}

#[then(expr = "ve el aviso de que ya no es admin")]
fn own_role_notice(world: &mut UiWorld) {
    let page = organization(world);
    let username = page.me().to_owned();
    assert_eq!(
        page.notice(),
        Some(&OrganizationNotice::RoleChanged {
            username,
            role: OrganizationRole::Member
        })
    );
}

#[then(regex = r#"^"([^"]*)" es (admin|miembro) en el servidor$"#)]
fn admin_role_on_server(world: &mut UiWorld, username: String, role: String) {
    world.server.with_account(&username, |account| {
        assert_eq!(account.role, organization_role(&role));
    });
}

#[given(expr = "le quitan el papel de admin a {string} en el servidor")]
#[when(expr = "le quitan el papel de admin a {string} en el servidor")]
fn removed_on_server(world: &mut UiWorld, username: String) {
    world.server.with_account(&username, |account| {
        account.role = OrganizationRole::Member;
    });
}

#[when(expr = "nombran admin a {string} en el servidor")]
fn appointed_on_server(world: &mut UiWorld, username: String) {
    world.server.with_account(&username, |account| {
        account.role = OrganizationRole::Admin;
    });
}

#[when(expr = "el servidor tarda en responder la lectura de los miembros")]
fn slow_members(world: &mut UiWorld) {
    world.slow_member_reads = true;
}

#[given(expr = "que el código del equipo tarda en llegar")]
fn slow_team_code(world: &mut UiWorld) {
    world.slow_team_code = true;
}

#[given(expr = "que la respuesta al cambio de admin se pierde")]
fn admin_answer_lost(world: &mut UiWorld) {
    world
        .server
        .lost
        .borrow_mut()
        .push(Call::ChangeOrganizationRole);
}

#[given(expr = "que el servidor no responde al cambio de admin")]
fn admin_no_answer(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::ChangeOrganizationRole, GatewayError::Unreachable);
}

#[given(expr = "que el servidor responde al cambio de admin con el error {string}")]
fn admin_change_fails(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::ChangeOrganizationRole, crate::support::refusal(code));
}

#[then(expr = "no se envía ninguna petición para cambiar el admin")]
fn no_admin_request(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ChangeOrganizationRole), 0);
}

#[then(expr = "se envía una sola petición para cambiar el admin")]
fn one_admin_request(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ChangeOrganizationRole), 1);
}

#[then(expr = "solo ve su propio correo")]
fn own_email_only(world: &mut UiWorld) {
    let page = organization(world);
    assert!(
        page.visible()
            .iter()
            .all(|member| member.email.is_some() == (member.username == page.me()))
    );
}

#[then(expr = "su papel en la sesión es miembro")]
fn session_role_member(world: &mut UiWorld) {
    let session = world.app().session().expect("no session");
    assert_eq!(session.organization.role, OrganizationRole::Member);
}

#[then(expr = "el filtro de estado es «Activos»")]
fn filter_is_active(world: &mut UiWorld) {
    assert_eq!(organization(world).filter(), MemberFilter::Active);
}

#[then(expr = "ve el aviso de que su papel ya no se lo permite")]
fn not_allowed_notice(world: &mut UiWorld) {
    assert_eq!(
        organization(world).notice(),
        Some(&OrganizationNotice::NotAllowed)
    );
}

#[then(expr = "ve el aviso de que no hubo respuesta al cambiar el papel")]
fn role_unreachable(world: &mut UiWorld) {
    assert_eq!(
        organization(world).notice(),
        Some(&OrganizationNotice::Failed(
            ceiba_ui::gateway::Failure::Unreachable
        ))
    );
}

#[then(expr = "ve el aviso del rechazo {string} sobre {string}")]
fn refusal_notice(world: &mut UiWorld, code: String, username: String) {
    let refusal = match code.as_str() {
        "owner_deactivated" => RoleRefusal::OwnerDeactivated,
        "account_deactivated" => RoleRefusal::AccountDeactivated,
        "member_expelled" => RoleRefusal::MemberExpelled,
        "target_is_owner" => RoleRefusal::TargetIsOwner,
        "account_not_found" => RoleRefusal::AccountNotFound,
        other => panic!("unknown refusal {other:?}"),
    };
    assert_eq!(
        organization(world).notice(),
        Some(&OrganizationNotice::RoleRefused { username, refusal })
    );
}
