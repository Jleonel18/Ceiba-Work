//! Steps of the plugins of an organization (E11-1, E11-2, E11-4) and of its projects
//! (E11-3).

use axum::http::Method;
use ceiba_plugins::domain::{InstalledPlugins, Plugin};
use cucumber::{given, then, when};
use serde_json::{Value, json};

use crate::HttpWorld;
use crate::steps::{last_json, project_path, send_json, send_without_body};
use crate::support::TestPorts;

fn path(world: &HttpWorld) -> String {
    let organization = world.organization.as_ref().expect("an organization");
    format!("/organizations/{organization}/plugins")
}

fn ids(list: &str) -> Vec<&str> {
    list.split(", ").collect()
}

pub(crate) async fn choose(
    world: &mut HttpWorld,
    browser: &str,
    workspace_use: &str,
    plugins: &str,
    revision: u32,
) {
    let body = json!({ "use": workspace_use, "chosen": ids(plugins), "revision": revision });
    let path = path(world);
    world.last = Some(send_json(world, browser, Method::PUT, path, body).await);
}

#[when(expr = "{string} pide el catálogo de plugins")]
async fn asks_catalogue(world: &mut HttpWorld, browser: String) {
    world.last = Some(send_without_body(world, &browser, Method::GET, "/plugins".to_owned()).await);
}

#[when(expr = "{string} pide los plugins de la organización")]
async fn asks_plugins(world: &mut HttpWorld, browser: String) {
    let path = path(world);
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[when(expr = "{string} elige el uso {string} con los plugins {string} sobre la revisión {int}")]
async fn chooses(
    world: &mut HttpWorld,
    browser: String,
    workspace_use: String,
    plugins: String,
    revision: u32,
) {
    choose(world, &browser, &workspace_use, &plugins, revision).await;
}

#[when(
    expr = "la aplicación elige el uso {string} con los plugins {string} sobre la revisión {int}"
)]
async fn app_chooses(world: &mut HttpWorld, workspace_use: String, plugins: String, revision: u32) {
    choose(world, "aplicación", &workspace_use, &plugins, revision).await;
}

fn plugins(world: &HttpWorld) -> Vec<Value> {
    last_json(world)["plugins"].as_array().unwrap().clone()
}

#[then(expr = "el catálogo ofrece {string} en ese orden")]
async fn catalogue_offers(world: &mut HttpWorld, expected: String) {
    let offered: Vec<_> = plugins(world)
        .iter()
        .map(|plugin| plugin["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(offered, ids(&expected));
}

#[then(expr = "en el catálogo {string} necesita {string}")]
async fn catalogue_needs(world: &mut HttpWorld, id: String, needed: String) {
    let plugins = plugins(world);
    let plugin = plugins.iter().find(|plugin| plugin["id"] == json!(id));
    assert_eq!(plugin.unwrap()["needs"], json!(needed));
}

#[then("la respuesta dice que no se ha elegido nada")]
async fn nothing_chosen(world: &mut HttpWorld) {
    let expected = json!({ "use": null, "chosen": [], "revision": 0, "kept": [] });
    assert_eq!(*last_json(world), expected);
}

#[then(expr = "la respuesta trae el uso {string}, los plugins {string} y la revisión {int}")]
async fn answers_choice(world: &mut HttpWorld, workspace_use: String, list: String, revision: u32) {
    let expected = json!({ "use": workspace_use, "chosen": ids(&list), "revision": revision });
    // `GET` also says which plugins keep data; choosing does not.
    let mut answer = last_json(world).clone();
    answer.as_object_mut().unwrap().remove("kept");
    assert_eq!(answer, expected);
}

#[given(expr = "que el servidor solo lleva los plugins {string}")]
async fn carries_only(world: &mut HttpWorld, list: String) {
    let plugins = ids(&list)
        .into_iter()
        .map(|id| Plugin::from_id(id).unwrap());
    let installed = InstalledPlugins::only(plugins).unwrap();
    world.reinstall(TestPorts::with_plugins(installed));
}

#[given(expr = "que el plugin {string} guardó datos de la organización")]
async fn stored_data(world: &mut HttpWorld, id: String) {
    let organization = world.organization.as_ref().expect("an organization");
    let organization = organization.parse().unwrap();
    world.ports.plugin_choices.store_data(
        ceiba_plugins::domain::OrganizationId::new(organization),
        Plugin::from_id(&id).unwrap(),
    );
}

#[when(expr = "{string} borra los datos del plugin {string}")]
async fn erases(world: &mut HttpWorld, browser: String, id: String) {
    let path = format!("{}/{id}/data", path(world));
    world.last = Some(send_without_body(world, &browser, Method::DELETE, path).await);
}

#[then(expr = "la respuesta dice que conservan datos {string}")]
async fn keep_data(world: &mut HttpWorld, list: String) {
    assert_eq!(last_json(world)["kept"], json!(ids(&list)));
}

#[then("la respuesta dice que ninguno conserva datos")]
async fn none_keeps_data(world: &mut HttpWorld) {
    assert_eq!(last_json(world)["kept"], json!([]));
}

async fn turn(world: &mut HttpWorld, browser: &str, id: &str, project: &str, on: bool) {
    let path = format!("{}/plugins/{id}", project_path(world, project));
    world.last = Some(send_json(world, browser, Method::PUT, path, json!({ "on": on })).await);
}

#[when(expr = "{string} pide los plugins del proyecto {string}")]
async fn asks_in_project(world: &mut HttpWorld, browser: String, project: String) {
    let path = format!("{}/plugins", project_path(world, &project));
    world.last = Some(send_without_body(world, &browser, Method::GET, path).await);
}

#[when(expr = "{string} apaga el plugin {string} en el proyecto {string}")]
async fn turns_off(world: &mut HttpWorld, browser: String, id: String, project: String) {
    turn(world, &browser, &id, &project, false).await;
}

#[when(expr = "{string} enciende el plugin {string} en el proyecto {string}")]
async fn turns_on(world: &mut HttpWorld, browser: String, id: String, project: String) {
    turn(world, &browser, &id, &project, true).await;
}

#[given(expr = "que {string} apagó el plugin {string} en el proyecto {string}")]
async fn turned_off(world: &mut HttpWorld, browser: String, id: String, project: String) {
    turn(world, &browser, &id, &project, false).await;
    let answered = plugins(world);
    assert!(answered.contains(&json!({ "id": id, "on": false })));
}

#[then(expr = "la respuesta trae los plugins del proyecto {string}")]
async fn answers_in_project(world: &mut HttpWorld, expected: String) {
    let expected: Vec<_> = expected
        .split(", ")
        .map(|one| {
            let (id, on) = one.split_once(' ').unwrap();
            json!({ "id": id, "on": on == "sí" })
        })
        .collect();
    assert_eq!(plugins(world), expected);
}
