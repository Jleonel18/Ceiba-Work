//! Steps of exporting and importing CSV files (E8-5).

use axum::body::Body;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, HOST};
use axum::http::{Method, Request};
use ceiba_http::API_PREFIX;
use cucumber::gherkin::Step;
use cucumber::{then, when};
use serde_json::{Value, json};

use crate::steps::{Call, SERVER_HOST, answer_of, last, last_json, project_path, send, send_from};
use crate::{Answer, HttpWorld};

const FIVE_MIB: usize = 5 * 1024 * 1024;

fn docstring(step: &Step) -> String {
    let text = step.docstring.as_deref().expect("a docstring");
    text.trim_start_matches('\n').to_owned()
}

fn path(world: &HttpWorld, key: &str, rest: &str) -> String {
    format!("{}/{rest}", project_path(world, key))
}

/// Sends a CSV file as the whole body, with its size in the request if
/// `declared`.
async fn upload(
    world: &mut HttpWorld,
    username: &str,
    path: String,
    file: Vec<u8>,
    declared: bool,
) -> Answer {
    let cookie = world.browsers[username].cookie().expect("a session");
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(format!("{API_PREFIX}{path}"))
        .header(HOST, SERVER_HOST)
        .header(COOKIE, format!("ceiba_session={cookie}"))
        .header(CONTENT_TYPE, "text/csv");
    if declared {
        request = request.header(CONTENT_LENGTH, file.len());
    }
    let request = request.body(Body::from(file)).unwrap();
    answer_of(&world.app, request).await
}

/// Looks at a file (`mira`) or imports it (`importa`).
async fn import(
    world: &mut HttpWorld,
    username: &str,
    verb: &str,
    key: &str,
    rest: &str,
    file: Vec<u8>,
) {
    let apply = match verb {
        "mira" => "false",
        "importa" => "true",
        other => panic!("unknown operation {other:?}"),
    };
    let path = path(world, key, &format!("import?apply={apply}{rest}"));
    world.last = Some(upload(world, username, path, file, true).await);
}

#[when(regex = r#"^"([^"]+)" (mira|importa) en el proyecto "([^"]+)" el archivo$"#)]
async fn imports(world: &mut HttpWorld, username: String, verb: String, key: String, step: &Step) {
    let file = docstring(step).into_bytes();
    import(world, &username, &verb, &key, "", file).await;
}

#[when(
    regex = r#"^"([^"]+)" importa en el proyecto "([^"]+)" el archivo creando los estados que faltan$"#
)]
async fn imports_creating(world: &mut HttpWorld, username: String, key: String, step: &Step) {
    let file = docstring(step).into_bytes();
    import(
        world,
        &username,
        "importa",
        &key,
        "&create_statuses=true",
        file,
    )
    .await;
}

#[when(regex = r#"^"([^"]+)" importa en el proyecto "([^"]+)" lo descargado$"#)]
async fn imports_the_download(world: &mut HttpWorld, username: String, key: String) {
    let file = last(world).text.clone().into_bytes();
    import(world, &username, "importa", &key, "", file).await;
}

fn rows(count: usize) -> Vec<u8> {
    format!("Summary\n{}", "Una\n".repeat(count)).into_bytes()
}

#[when(regex = r#"^"([^"]+)" (mira|importa) en el proyecto "([^"]+)" un archivo (.+)$"#)]
async fn imports_a_made_file(
    world: &mut HttpWorld,
    username: String,
    verb: String,
    key: String,
    kind: String,
) {
    let mut declared = true;
    let file = match kind.as_str() {
        "vacío" => Vec::new(),
        "que no es UTF-8" => b"Summary\nAccesi\xf3n\n".to_vec(),
        "con comillas sin cerrar" => b"Summary\n\"Uno\nDos\n".to_vec(),
        "sin columna de título" => b"Status\nHecho\n".to_vec(),
        "de 30 filas" => rows(30),
        "de 31 filas" => rows(31),
        "de 501 filas" => rows(501),
        "de 5 MiB justos" => sized(FIVE_MIB),
        "de 5 MiB y un byte diciendo su tamaño" => sized(FIVE_MIB + 1),
        "de 5 MiB y un byte sin decir su tamaño" => {
            declared = false;
            sized(FIVE_MIB + 1)
        }
        other => panic!("unknown file {other:?}"),
    };
    let apply = if verb == "mira" { "false" } else { "true" };
    let path = path(world, &key, &format!("import?apply={apply}"));
    world.last = Some(upload(world, &username, path, file, declared).await);
}

/// A readable file of exactly `size` bytes.
fn sized(size: usize) -> Vec<u8> {
    let mut file = b"Summary\n".to_vec();
    file.resize(size, b'a');
    file
}

#[when(regex = r#"^"([^"]+)" pide en el proyecto "([^"]+)" la importación "(.*)"$"#)]
async fn imports_raw_query(world: &mut HttpWorld, username: String, key: String, rest: String) {
    let path = path(world, &key, &format!("import{rest}"));
    world.last = Some(upload(world, &username, path, rows(1), true).await);
}

#[when(regex = r#"^alguien sin sesión importa en el proyecto "([^"]+)" un archivo$"#)]
async fn anonymous_imports(world: &mut HttpWorld, key: String) {
    let call = Call::new(Method::POST, path(world, &key, "import"));
    world.last = Some(send(&world.app, call).await);
}

#[when(regex = r#"^"([^"]+)" exporta el proyecto "([^"]+)"(?: con "([^"]*)")?$"#)]
async fn exports(world: &mut HttpWorld, username: String, key: String, rest: String) {
    let call = Call::new(Method::GET, path(world, &key, &format!("export{rest}")));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(regex = r#"^alguien sin sesión exporta el proyecto "([^"]+)"$"#)]
async fn anonymous_exports(world: &mut HttpWorld, key: String) {
    let call = Call::new(Method::GET, path(world, &key, "export"));
    world.last = Some(send(&world.app, call).await);
}

#[then(expr = "la respuesta es la descarga del archivo {string}")]
async fn is_download(world: &mut HttpWorld, name: String) {
    let headers = &last(world).headers;
    let header = |name| headers.get(name).and_then(|value| value.to_str().ok());
    assert_eq!(header(CONTENT_TYPE), Some("text/csv; charset=utf-8"));
    assert_eq!(
        header(CONTENT_DISPOSITION),
        Some(format!("attachment; filename*=UTF-8''{name}").as_str())
    );
    assert_eq!(headers["x-content-type-options"], "nosniff");
}

/// The lines of the downloaded file, without its byte order mark.
fn lines(world: &HttpWorld) -> Vec<&str> {
    let text = &last(world).text;
    let text = text.strip_prefix('\u{feff}').expect("a byte order mark");
    text.split_terminator("\r\n").collect()
}

#[then(regex = r"^la primera línea del archivo es «(.*)»$")]
async fn first_line(world: &mut HttpWorld, expected: String) {
    assert_eq!(lines(world)[0], expected);
}

#[then(regex = r"^el archivo tiene una línea que empieza por «(.*)»$")]
async fn has_line(world: &mut HttpWorld, start: String) {
    let lines = lines(world);
    assert!(
        lines.iter().any(|line| line.starts_with(&start)),
        "{lines:#?}"
    );
}

#[then(expr = "el archivo tiene {int} tareas")]
async fn has_issues(world: &mut HttpWorld, count: usize) {
    assert_eq!(lines(world).len(), count + 1);
}

#[then("la importación responde")]
async fn answers(world: &mut HttpWorld, step: &Step) {
    let expected: Value = serde_json::from_str(&docstring(step)).unwrap();
    assert_eq!(last_json(world), &expected);
}

/// Asks as `luis`, without replacing the answer the scenario looks at.
async fn read(world: &mut HttpWorld, key: &str, rest: &str) -> Value {
    let call = Call::new(Method::GET, path(world, key, rest));
    let answer = send_from(world, "luis", call).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    answer.json.unwrap()
}

#[then(expr = "el proyecto {string} sigue con {int} tareas")]
async fn issue_count(world: &mut HttpWorld, key: String, count: usize) {
    let listed = read(world, &key, "issues").await;
    assert_eq!(listed["issues"].as_array().unwrap().len(), count);
}

#[then(expr = "el flujo de {string} queda con los estados {string}")]
async fn statuses(world: &mut HttpWorld, key: String, names: String) {
    let workflow = read(world, &key, "workflow").await;
    let found: Vec<&Value> = workflow["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|status| &status["name"])
        .collect();
    assert_eq!(json!(found), json!(names.split(", ").collect::<Vec<_>>()));
}
