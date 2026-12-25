//! Steps of the search of issues (E8-1).

use axum::http::Method;
use cucumber::{then, when};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::HttpWorld;
use crate::local::APP;
use crate::steps::{Call, issue_id_of, last_json, project_path, send, send_from};

fn search_path(world: &HttpWorld, key: &str, rest: &str) -> String {
    format!("{}/search{rest}", project_path(world, key))
}

fn query_string(query: &str, language: Option<&str>) -> String {
    let mut rest = format!("?q={}", utf8_percent_encode(query, NON_ALPHANUMERIC));
    if let Some(language) = language {
        rest.push_str("&language=");
        rest.push_str(language);
    }
    rest
}

async fn get(world: &mut HttpWorld, username: &str, path: String) {
    let call = Call::new(Method::GET, path);
    world.last = Some(send_from(world, username, call).await);
}

#[when(
    regex = r#"^"([^"]+)" busca en el proyecto "([^"]+)" la consulta «(.*)»(?: en "([a-z]+)")?$"#
)]
async fn searches(
    world: &mut HttpWorld,
    username: String,
    key: String,
    query: String,
    language: String,
) {
    let language = Some(language.as_str()).filter(|language| !language.is_empty());
    let path = search_path(world, &key, &query_string(&query, language));
    get(world, &username, path).await;
}

#[when(regex = r#"^la aplicación busca en el proyecto "([^"]+)" la consulta «(.*)»$"#)]
async fn app_searches(world: &mut HttpWorld, key: String, query: String) {
    let path = search_path(world, &key, &query_string(&query, None));
    get(world, APP, path).await;
}

#[when(regex = r#"^alguien sin sesión busca en el proyecto "([^"]+)" la consulta «(.*)»$"#)]
async fn anonymous_searches(world: &mut HttpWorld, key: String, query: String) {
    let path = search_path(world, &key, &query_string(&query, None));
    world.last = Some(send(&world.app, Call::new(Method::GET, path)).await);
}

#[when(regex = r#"^"([^"]+)" pide en el proyecto "([^"]+)" la búsqueda "(.*)"$"#)]
async fn asks_raw(world: &mut HttpWorld, username: String, key: String, rest: String) {
    let path = search_path(world, &key, &rest);
    get(world, &username, path).await;
}

#[when(expr = "{string} busca en el proyecto {string} una consulta de {int} caracteres")]
async fn searches_long(world: &mut HttpWorld, username: String, key: String, length: usize) {
    let start = "titulo ~ \"";
    let query = format!("{start}{}\"", "a".repeat(length - start.len() - 1));
    let path = search_path(world, &key, &query_string(&query, None));
    get(world, &username, path).await;
}

#[when(expr = "{string} busca en el proyecto {string} una consulta de {int} condiciones")]
async fn searches_complex(world: &mut HttpWorld, username: String, key: String, tests: usize) {
    let query = vec!["puntos = 1"; tests].join(" y ");
    let path = search_path(world, &key, &query_string(&query, None));
    get(world, &username, path).await;
}

#[then(regex = r#"^la búsqueda trae las tareas (.+)$"#)]
async fn finds(world: &mut HttpWorld, keys: String) {
    let expected: Vec<String> = keys
        .split('"')
        .skip(1)
        .step_by(2)
        .map(|key| issue_id_of(world, key))
        .collect();
    assert_eq!(
        last_json(world)["issue_ids"],
        serde_json::json!(expected),
        "{}",
        last_json(world)
    );
}

#[then("la búsqueda no trae ninguna tarea")]
async fn finds_nothing(world: &mut HttpWorld) {
    assert_eq!(last_json(world)["issue_ids"], serde_json::json!([]));
}

#[then(regex = r"^la búsqueda dice la consulta «(.*)»$")]
async fn says_query(world: &mut HttpWorld, query: String) {
    assert_eq!(last_json(world)["query"], serde_json::json!(query));
}

#[then(expr = "el problema dice la posición {int} y el término {string}")]
async fn problem_has_both(world: &mut HttpWorld, position: u64, term: String) {
    let problem = last_json(world);
    assert_eq!(
        problem["position"],
        serde_json::json!(position),
        "{problem}"
    );
    assert_eq!(problem["term"], serde_json::json!(term), "{problem}");
}

#[then(expr = "el problema dice la posición {int} y no dice el término")]
async fn problem_has_position(world: &mut HttpWorld, position: u64) {
    let problem = last_json(world);
    assert_eq!(
        problem["position"],
        serde_json::json!(position),
        "{problem}"
    );
    assert_eq!(problem.get("term"), None, "{problem}");
}

#[then(expr = "el problema no dice la posición y dice el término {string}")]
async fn problem_has_term(world: &mut HttpWorld, term: String) {
    let problem = last_json(world);
    assert_eq!(problem.get("position"), None, "{problem}");
    assert_eq!(problem["term"], serde_json::json!(term), "{problem}");
}

/// The problem of a query also says where it does not fit, so its body has
/// more than the one of `con el error`.
#[then(expr = "el servidor responde {int} con el error de consulta {string}")]
async fn answers_query_error(world: &mut HttpWorld, status: u16, code: String) {
    let problem = last_json(world);
    assert_eq!(problem["status"], serde_json::json!(status), "{problem}");
    assert_eq!(problem["code"], serde_json::json!(code), "{problem}");
    assert_eq!(crate::steps::last(world).status, status);
}
