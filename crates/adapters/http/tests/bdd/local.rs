//! Steps of local mode (E13-1, D63): the API inside the desktop, where
//! every request acts as the local account and no cookie is read.
//!
//! The application is a browser of the world that never gets a cookie, so
//! the helpers of the other stories send its requests unchanged.

use axum::http::Method;
use axum::http::header::SET_COOKIE;
use ceiba_http::HttpConfig;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::steps::{
    account_id_text, close_body, close_sprint, create_issue, create_project, create_sprint,
    issue_id_of, issue_path, last, last_json, plan_issue, prepare_workflow, project_path,
    read_issue, send_json, send_move, send_without_body, sprint_id_of, sprints_path, start_sprint,
    status_id_of,
};
use crate::watchers::history_path;

/// The name of the application's browser in the world.
pub(crate) const APP: &str = "aplicación";

/// The project the scenario created: local scenarios have one.
fn the_project(world: &HttpWorld) -> String {
    let mut keys = world.projects.keys();
    let key = keys.next().expect("a project was created").clone();
    assert!(keys.next().is_none(), "the scenario has one project");
    key
}

/// The project of an issue key: `LOC` of `LOC-1`.
fn project_of(issue_key: &str) -> &str {
    issue_key.rsplit_once('-').expect("an issue key").0
}

#[given("una API en modo local recién instalada")]
async fn fresh_local_api(world: &mut HttpWorld) {
    assert_eq!(world.ports.accounts.inner.account_count(), 0);
    assert_eq!(world.ports.organizations.organization_count(), 0);
    let config = HttpConfig {
        local_mode: true,
        ..world.config.clone()
    };
    world.reconfigure(config);
}

#[when("la aplicación consulta el estado del servidor")]
async fn app_asks_server_status(world: &mut HttpWorld) {
    let answer = send_without_body(world, APP, Method::GET, "/server".to_owned()).await;
    world.last = Some(answer);
}

#[then(expr = "la respuesta dice que el modo es {string}")]
async fn answer_mode(world: &mut HttpWorld, mode: String) {
    assert_eq!(last_json(world)["mode"], json!(mode));
}

#[then(regex = r"^la respuesta dice que el espacio de trabajo (no )?está abierto$")]
async fn answer_workspace_open(world: &mut HttpWorld, not: String) {
    assert_eq!(last_json(world)["open"], json!(not.is_empty()));
}

#[when("la aplicación consulta quién soy")]
async fn app_asks_who_i_am(world: &mut HttpWorld) {
    let answer = send_without_body(world, APP, Method::GET, "/me".to_owned()).await;
    world.last = Some(answer);
}

/// Opens the local workspace and remembers its organization when it opens.
async fn open_workspace(world: &mut HttpWorld, username: &str, organization_name: &str) {
    let body = json!({ "username": username, "organization_name": organization_name });
    let answer = send_json(world, APP, Method::POST, "/workspace".to_owned(), body).await;
    if answer.status == 201 {
        let organization = answer.json.as_ref().unwrap()["organization_id"]
            .as_str()
            .unwrap()
            .to_owned();
        world.organization = Some(organization);
    }
    world.last = Some(answer);
}

#[when(
    expr = "la aplicación abre el espacio de trabajo local como {string} con la organización {string}"
)]
async fn app_opens_workspace(world: &mut HttpWorld, username: String, organization_name: String) {
    open_workspace(world, &username, &organization_name).await;
}

#[given(
    expr = "que la aplicación abrió el espacio de trabajo local como {string} con la organización {string}"
)]
async fn app_opened_workspace(world: &mut HttpWorld, username: String, organization_name: String) {
    open_workspace(world, &username, &organization_name).await;
    let answer = last(world);
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[then("no se envía ninguna cookie de sesión")]
async fn no_cookie_is_sent(world: &mut HttpWorld) {
    assert!(last(world).headers.get(SET_COOKIE).is_none());
}

#[then(expr = "la respuesta dice que soy {string}, sin email")]
async fn answer_says_i_am_without_email(world: &mut HttpWorld, username: String) {
    let account_id = account_id_text(world, &username).await;
    let body = last_json(world);
    assert_eq!(body["username"], json!(username));
    assert_eq!(body["email"], Value::Null);
    assert_eq!(body["account_id"], json!(account_id));
}

#[then(expr = "la respuesta dice que soy owner de la organización {string}")]
async fn answer_says_owner_of(world: &mut HttpWorld, name: String) {
    let organizations = last_json(world)["organizations"]
        .as_array()
        .expect("a list of organizations");
    assert_eq!(organizations.len(), 1, "{organizations:?}");
    assert_eq!(organizations[0]["name"], json!(name));
    assert_eq!(organizations[0]["role"], json!("owner"));
    assert_eq!(organizations[0]["expelled"], json!(false));
}

#[given(expr = "que la aplicación creó el proyecto {string} con la clave {string}")]
async fn app_created_project(world: &mut HttpWorld, name: String, key: String) {
    let answer = create_project(world, APP, &name, &key, "scrum").await;
    assert_eq!(answer.status, 201, "{}", answer.text);
    prepare_workflow(world, &key).await;
}

#[when(expr = "la aplicación crea el proyecto {string} con la clave {string}")]
async fn app_creates_project(world: &mut HttpWorld, name: String, key: String) {
    let answer = create_project(world, APP, &name, &key, "scrum").await;
    if answer.status == 201 {
        prepare_workflow(world, &key).await;
    }
    world.last = Some(answer);
}

/// A request line of the scenario, `GET /organizations/{org}/members`, with
/// its markers replaced: `{org}` by the organization and `{LOC}` by the
/// project with that key.
#[when(expr = "la aplicación pide {string}")]
async fn app_requests(world: &mut HttpWorld, line: String) {
    let (method, path) = line.split_once(' ').expect("a method and a path");
    let organization = world
        .organization
        .clone()
        .expect("the workspace was opened");
    let mut path = path.replace("{org}", &organization);
    if path.contains("{LOC}") {
        let project = project_path(world, "LOC");
        let id = project.rsplit('/').next().unwrap_or_default().to_owned();
        path = path.replace("{LOC}", &id);
    }
    let method = method.parse::<Method>().expect("an HTTP method");
    world.last = Some(send_without_body(world, APP, method, path).await);
}

#[when(
    expr = "la aplicación crea en el proyecto {string} una tarea de tipo {string} con el título {string}"
)]
async fn app_creates_issue(world: &mut HttpWorld, key: String, issue_type: String, title: String) {
    let body = json!({ "type": issue_type, "title": title });
    world.last = Some(create_issue(world, APP, &key, body).await);
}

#[when(regex = r#"^la aplicación crea en el proyecto "([^"]+)" un sprint con el cuerpo (.+)$"#)]
async fn app_creates_sprint(world: &mut HttpWorld, key: String, body: String) {
    world.last = Some(create_sprint(world, APP, &key, &body).await);
}

#[when(expr = "la aplicación planifica las tareas {string} y {string} en el sprint {string}")]
async fn app_plans_issues(world: &mut HttpWorld, first: String, second: String, sprint: String) {
    for issue_key in [first, second] {
        let key = project_of(&issue_key).to_owned();
        plan_issue(world, APP, &issue_key, &key, &sprint).await;
    }
}

/// The revision the sprint has now, as the list of the project answers it.
async fn sprint_revision(world: &mut HttpWorld, key: &str, name: &str) -> u64 {
    let path = sprints_path(world, key);
    let answer = send_without_body(world, APP, Method::GET, path).await;
    answer.json.as_ref().expect("a list of sprints")["sprints"]
        .as_array()
        .expect("a list of sprints")
        .iter()
        .find(|sprint| sprint["name"] == json!(name))
        .unwrap_or_else(|| panic!("no sprint {name:?} is listed"))["revision"]
        .as_u64()
        .expect("a revision")
}

#[when(expr = "la aplicación inicia el sprint {string}")]
async fn app_starts_sprint(world: &mut HttpWorld, name: String) {
    let key = the_project(world);
    let revision = sprint_revision(world, &key, &name).await;
    world.last = Some(start_sprint(world, APP, &key, &name, revision).await);
}

#[when(expr = "la aplicación mueve la tarea {string} al estado {string}")]
async fn app_moves_issue(world: &mut HttpWorld, issue_key: String, status: String) {
    let key = project_of(&issue_key).to_owned();
    let from = read_issue(world, &key, &issue_key).await["status_id"].clone();
    let body = json!({ "from": from, "to": status_id_of(world, &key, &status).await });
    let path = issue_path(world, &key, &issue_key);
    world.last = Some(send_move(world, APP, path, body).await);
}

#[when(expr = "la aplicación cierra el sprint {string} moviendo lo pendiente al sprint {string}")]
async fn app_closes_sprint(world: &mut HttpWorld, name: String, move_to: String) {
    let key = the_project(world);
    let revision = sprint_revision(world, &key, &name).await;
    let body = close_body(world, revision, "a", &move_to);
    world.last = Some(close_sprint(world, APP, &key, &name, body).await);
}

#[then(regex = r#"^la tarea "([^"]+)" (?:sigue|está) en el sprint "([^"]+)"$"#)]
async fn issue_is_in_sprint(world: &mut HttpWorld, issue_key: String, sprint: String) {
    let key = project_of(&issue_key).to_owned();
    let sprint = sprint_id_of(world, &sprint);
    assert_eq!(
        read_issue(world, &key, &issue_key).await["sprint_id"],
        json!(sprint)
    );
}

#[then(expr = "el historial de la tarea {string} lo firma {string}")]
async fn history_signed_by(world: &mut HttpWorld, issue_key: String, username: String) {
    let key = project_of(&issue_key).to_owned();
    let issue = issue_id_of(world, &issue_key);
    let path = history_path(world, &key, &issue);
    let answer = send_without_body(world, APP, Method::GET, path).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let account_id = account_id_text(world, &username).await;
    let entries = answer.json.as_ref().expect("a history")["entries"]
        .as_array()
        .expect("a list of history entries")
        .clone();
    assert!(!entries.is_empty());
    for entry in entries {
        assert_eq!(entry["actor_id"], json!(account_id), "{entry}");
    }
}
