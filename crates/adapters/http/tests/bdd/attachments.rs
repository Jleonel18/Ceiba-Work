//! Step definitions of the routes of the files of an issue (E4-6, D82).

use axum::http::Method;
use cucumber::{given, then, when};
use serde_json::json;

use crate::HttpWorld;
use crate::steps::{
    account_id_text, issue_id_of, issues_path, last, last_json, send_raw, send_without_body,
};

fn encoded(name: &str) -> String {
    name.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

async fn attach(
    world: &mut HttpWorld,
    username: &str,
    (project, issue): (&str, &str),
    query: &str,
    content: String,
) {
    let path = format!(
        "{}/{}/attachments",
        issues_path(world, project),
        issue_id_of(world, issue)
    );
    let answer = send_raw(world, username, format!("{path}?{query}"), content).await;
    if let Some(json) = answer.json.as_ref().filter(|_| answer.status == 201) {
        let name = json["file_name"].as_str().unwrap().to_owned();
        let id = json["attachment_id"].as_str().unwrap();
        let issue = json["issue_id"].as_str().unwrap();
        world
            .files
            .insert(name, format!("{issue}/attachments/{id}"));
    }
    world.last = Some(answer);
}

fn file_path(world: &HttpWorld, project: &str, name: &str) -> String {
    let file = world
        .files
        .get(name)
        .unwrap_or_else(|| panic!("no file {name:?} was attached"));
    format!("{}/{file}", issues_path(world, project))
}

#[when(
    expr = "{string} adjunta a la tarea {string} del proyecto {string} el archivo {string} con el contenido {string}"
)]
async fn attaches(
    world: &mut HttpWorld,
    username: String,
    issue: String,
    project: String,
    name: String,
    content: String,
) {
    let query = format!("name={}", encoded(&name));
    attach(world, &username, (&project, &issue), &query, content).await;
}

#[given(
    expr = "que {string} adjuntó a la tarea {string} del proyecto {string} el archivo {string} con el contenido {string}"
)]
async fn attached(
    world: &mut HttpWorld,
    username: String,
    issue: String,
    project: String,
    name: String,
    content: String,
) {
    attaches(world, username, issue, project, name, content).await;
    assert_eq!(last(world).status, 201);
}

#[given(expr = "que el servidor deja {int} bytes para los archivos de cada organización")]
async fn room_for_files(world: &mut HttpWorld, bytes: u64) {
    let config = ceiba_http::HttpConfig {
        attachment_bytes_per_organization: Some(bytes),
        ..world.config.clone()
    };
    world.reconfigure(config);
}

#[given(expr = "que {string} adjuntó {int} archivos a la tarea {string} del proyecto {string}")]
async fn attached_many(
    world: &mut HttpWorld,
    username: String,
    count: usize,
    issue: String,
    project: String,
) {
    for _ in 0..count {
        let place = (project.as_str(), issue.as_str());
        attach(world, &username, place, "name=a.txt", "Hola".to_owned()).await;
        assert_eq!(last(world).status, 201);
    }
}

#[when(
    expr = "{string} adjunta a la tarea {string} del proyecto {string} con la consulta {string} un contenido de {int} bytes"
)]
async fn attaches_with_query(
    world: &mut HttpWorld,
    username: String,
    issue: String,
    project: String,
    query: String,
    size: usize,
) {
    let content = "a".repeat(size);
    attach(world, &username, (&project, &issue), &query, content).await;
}

#[when(
    expr = "{string} adjunta a la tarea {string} del proyecto {string} un archivo con un nombre de {int} caracteres"
)]
async fn attaches_long_name(
    world: &mut HttpWorld,
    username: String,
    issue: String,
    project: String,
    characters: usize,
) {
    let query = format!("name={}", "a".repeat(characters));
    let place = (project.as_str(), issue.as_str());
    attach(world, &username, place, &query, "Hola".to_owned()).await;
}

#[when(expr = "{string} consulta los archivos de la tarea {string} del proyecto {string}")]
async fn lists(world: &mut HttpWorld, username: String, issue: String, project: String) {
    let path = format!(
        "{}/{}/attachments",
        issues_path(world, &project),
        issue_id_of(world, &issue)
    );
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
}

#[when(expr = "{string} pide el archivo {string} del proyecto {string}")]
async fn asks(world: &mut HttpWorld, username: String, name: String, project: String) {
    let path = file_path(world, &project, &name);
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
}

#[when(expr = "alguien sin sesión pide el archivo {string} del proyecto {string}")]
async fn asks_without_session(world: &mut HttpWorld, name: String, project: String) {
    asks(world, "nadie".to_owned(), name, project).await;
}

#[when(expr = "{string} descarga el archivo {string} del proyecto {string}")]
async fn downloads(world: &mut HttpWorld, username: String, name: String, project: String) {
    let path = format!("{}?download=1", file_path(world, &project, &name));
    world.last = Some(send_without_body(world, &username, Method::GET, path).await);
}

#[when(expr = "{string} quita el archivo {string} del proyecto {string}")]
async fn removes(world: &mut HttpWorld, username: String, name: String, project: String) {
    let path = file_path(world, &project, &name);
    world.last = Some(send_without_body(world, &username, Method::DELETE, path).await);
}

#[then(
    expr = "el archivo de la respuesta es de {string}, se llama {string}, es {string}, pesa {int} y es una imagen"
)]
async fn answer_file(
    world: &mut HttpWorld,
    username: String,
    name: String,
    media_type: String,
    size: u64,
) {
    let uploader = account_id_text(world, &username).await;
    let json = last_json(world);
    assert_eq!(json["uploader_id"], json!(uploader));
    assert_eq!(json["file_name"], json!(name));
    assert_eq!(json["media_type"], json!(media_type));
    assert_eq!(json["size"], json!(size));
    assert_eq!(json["image"], json!(true));
    assert_eq!(json["created_at"], json!("2026-12-24T15:00:00Z"));
}

fn header(world: &HttpWorld, name: &str) -> String {
    last(world)
        .headers
        .get(name)
        .unwrap_or_else(|| panic!("no header {name}"))
        .to_str()
        .unwrap()
        .to_owned()
}

#[then(expr = "recibe el contenido {string} de tipo {string}")]
async fn receives(world: &mut HttpWorld, content: String, media_type: String) {
    assert_eq!(last(world).text, content);
    assert_eq!(header(world, "content-type"), media_type);
}

#[then(regex = r#"^el navegador lo (muestra|descarga) con el nombre "([^"]+)"$"#)]
async fn disposition(world: &mut HttpWorld, how: String, name: String) {
    let how = match how.as_str() {
        "muestra" => "inline",
        _ => "attachment",
    };
    assert_eq!(
        header(world, "content-disposition"),
        format!("{how}; filename*=UTF-8''{name}")
    );
}

#[then("el navegador no adivina otro tipo ni ejecuta nada")]
async fn runs_nothing(world: &mut HttpWorld) {
    assert_eq!(header(world, "x-content-type-options"), "nosniff");
    assert_eq!(
        header(world, "content-security-policy"),
        "default-src 'none'; sandbox"
    );
}

#[then(expr = "la respuesta trae los archivos {string}")]
async fn answer_has_files(world: &mut HttpWorld, names: String) {
    let files = last_json(world)["attachments"].as_array().unwrap().clone();
    let seen: Vec<&str> = files
        .iter()
        .map(|file| file["file_name"].as_str().unwrap())
        .collect();
    assert_eq!(seen.join(", "), names);
}

#[then(
    expr = "el historial de la tarea {string} del proyecto {string} dice {string} para {string}"
)]
async fn history_says(
    world: &mut HttpWorld,
    issue: String,
    project: String,
    expected: String,
    username: String,
) {
    let path = format!(
        "{}/{}/history",
        issues_path(world, &project),
        issue_id_of(world, &issue)
    );
    let answer = send_without_body(world, &username, Method::GET, path).await;
    let json = answer.json.unwrap();
    let entries: Vec<String> = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["file_name"].is_string())
        .map(|entry| {
            format!(
                "{} {}",
                entry["kind"].as_str().unwrap(),
                entry["file_name"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(entries.join(", "), expected);
}
