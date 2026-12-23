//! Steps of the GitHub plugin (E12-1, E12-2, E12-3).

use axum::http::Method;
use ceiba_github::application::ports::GitHubError;
use ceiba_github::domain::{Pull, PullState, PullStatus, RepositoryName};
use ceiba_kernel::Timestamp;
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::steps::{issue_id_of, last, last_json, send_json, send_without_body};

fn project_path(world: &HttpWorld, project: &str) -> String {
    let organization = world.organization.as_ref().expect("an organization");
    let project = &world.projects[project];
    format!("/organizations/{organization}/projects/{project}")
}

fn repository_path(world: &HttpWorld, project: &str) -> String {
    let repository = world.github_repository.as_ref().expect("a repository");
    format!("{}/github/{repository}", project_path(world, project))
}

#[given(expr = "que en GitHub el token {string} abre {string}, con un PR {int} {string} fusionado")]
async fn exists(world: &mut HttpWorld, token: String, name: String, number: u32, title: String) {
    let github = &world.ports.github;
    github.has(RepositoryName::parse(&name));
    github.accepts(&token);
    github.change(|activity| {
        activity.pulls.push(Pull {
            number,
            title,
            branch: "publicar".to_owned(),
            url: format!("https://github.com/{name}/pull/{number}"),
            author: Some("luis".to_owned()),
            updated_at: Timestamp::UNIX_EPOCH,
            status: PullStatus {
                state: PullState::Merged,
                checks: None,
                review: None,
            },
            commits: Vec::new(),
        });
    });
}

#[given("que GitHub no contesta")]
async fn does_not_answer(world: &mut HttpWorld) {
    let failure = GitHubError::Unreachable("timeout".to_owned());
    world.ports.github.fails(Some(failure));
}

#[when(expr = "{string} conecta el proyecto {string} con {string} y el token {string}")]
async fn connects(
    world: &mut HttpWorld,
    browser: String,
    project: String,
    name: String,
    token: String,
) {
    let path = format!("{}/github", project_path(world, &project));
    let body = json!({ "name": name, "token": token });
    let answer = send_json(world, &browser, Method::POST, path, body).await;
    if answer.status == 201 {
        let id = answer.json.as_ref().unwrap()["id"].as_str().unwrap();
        world.github_repository = Some(id.to_owned());
    }
    world.last = Some(answer);
}

#[given(
    expr = "que {string} conectó y sincronizó el proyecto {string} con {string} y el token {string}"
)]
async fn connected(
    world: &mut HttpWorld,
    browser: String,
    project: String,
    name: String,
    token: String,
) {
    connects(world, browser.clone(), project.clone(), name, token).await;
    assert_eq!(last(world).status, 201);
    syncs(world, browser, project).await;
    assert_eq!(last_json(world)["problem"], Value::Null);
}

#[when(expr = "{string} sincroniza el repositorio del proyecto {string}")]
async fn syncs(world: &mut HttpWorld, browser: String, project: String) {
    let path = format!("{}/sync", repository_path(world, &project));
    world.last = Some(send_without_body(world, &browser, Method::POST, path).await);
}

#[when(expr = "{string} desconecta el repositorio del proyecto {string}")]
async fn disconnects(world: &mut HttpWorld, browser: String, project: String) {
    let path = repository_path(world, &project);
    world.last = Some(send_without_body(world, &browser, Method::DELETE, path).await);
}

#[when(expr = "{string} pide los repositorios del proyecto {string}")]
async fn lists(world: &mut HttpWorld, browser: String, project: String) {
    let path = format!("{}/github", project_path(world, &project));
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[when(expr = "{string} pide lo que GitHub tiene de la tarea {string}")]
async fn asks_issue(world: &mut HttpWorld, browser: String, key: String) {
    let (project, _) = key.split_once('-').unwrap();
    let issue = issue_id_of(world, &key);
    let path = format!("{}/issues/{issue}/github", project_path(world, project));
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[then(expr = "la respuesta no contiene {string}")]
async fn does_not_hold(world: &mut HttpWorld, text: String) {
    assert!(!last_json(world).to_string().contains(&text));
}

#[then(expr = "la respuesta trae el repositorio {string} sin sincronizar")]
async fn brings_repository(world: &mut HttpWorld, name: String) {
    let expected = json!({
        "on": true,
        "can_connect": true,
        "repositories": [{
            "id": world.github_repository,
            "name": name,
            "synced_at": null,
            "problem": null,
        }],
    });
    assert_eq!(*last_json(world), expected);
}

#[then("la respuesta dice que el plugin de GitHub no está")]
async fn plugin_off(world: &mut HttpWorld) {
    let expected = json!({ "on": false, "can_connect": false, "repositories": [] });
    assert_eq!(*last_json(world), expected);
}

#[then(expr = "la respuesta dice que GitHub está apagado y sigue conectado {string}")]
async fn off_but_connected(world: &mut HttpWorld, name: String) {
    let answer = last_json(world);
    assert_eq!(
        (&answer["on"], &answer["can_connect"]),
        (&json!(false), &json!(false))
    );
    let names: Vec<_> = answer["repositories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["name"])
        .collect();
    assert_eq!(names, [&json!(name)]);
}

#[then("la respuesta dice que no hay nada de GitHub")]
async fn nothing(world: &mut HttpWorld) {
    assert_eq!(*last_json(world), json!({ "on": false, "items": [] }));
}

#[then(expr = "la respuesta trae el problema {string}")]
async fn brings_problem(world: &mut HttpWorld, problem: String) {
    assert_eq!(last_json(world)["problem"], json!(problem));
}

#[then(expr = "la respuesta trae el PR {int} {string} {string} de {string}")]
async fn brings_pull(
    world: &mut HttpWorld,
    number: u32,
    title: String,
    state: String,
    name: String,
) {
    let expected = json!({
        "on": true,
        "items": [{
            "kind": "pull",
            "repository": name,
            "id": number.to_string(),
            "title": title,
            "url": format!("https://github.com/{name}/pull/{number}"),
            "author": "luis",
            "updated_at": "1970-01-01T00:00:00Z",
            "state": state,
            "checks": null,
            "review": null,
        }],
    });
    assert_eq!(*last_json(world), expected);
}
