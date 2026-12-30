//! Step definitions of the routes to administer any project (E3-4, D104).

use axum::http::Method;
use ceiba_kernel::{Clock, Id};
use cucumber::gherkin::Step;
use cucumber::{then, when};

use crate::HttpWorld;
use crate::steps::{Call, account_id_text, last_json, organization, send, send_from};

fn path(world: &HttpWorld, rest: &str) -> String {
    format!(
        "/organizations/{}/administration/projects{rest}",
        organization(world)
    )
}

fn project(world: &HttpWorld, key: &str) -> String {
    path(world, &format!("/{}", world.projects[key]))
}

#[when(expr = "{string} consulta los proyectos de la organización")]
async fn lists(world: &mut HttpWorld, username: String) {
    let call = Call::new(Method::GET, path(world, ""));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} pasa a administrar el proyecto {string}")]
async fn becomes_admin(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::POST, project(world, &key));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} pasa a administrar un proyecto que no existe")]
async fn becomes_admin_of_nothing(world: &mut HttpWorld, username: String) {
    let nowhere = Id::new_v7(world.ports.clock.now());
    let call = Call::new(Method::POST, path(world, &format!("/{nowhere}")));
    world.last = Some(send_from(world, &username, call).await);
}

#[when("un navegador sin sesión consulta los proyectos de la organización")]
async fn lists_without_session(world: &mut HttpWorld) {
    let call = Call::new(Method::GET, path(world, ""));
    world.last = Some(send(&world.app, call).await);
}

#[when(expr = "un navegador sin sesión pasa a administrar el proyecto {string}")]
async fn becomes_admin_without_session(world: &mut HttpWorld, key: String) {
    let call = Call::new(Method::POST, project(world, &key));
    world.last = Some(send(&world.app, call).await);
}

#[then("la respuesta trae estos proyectos de la organización:")]
async fn answer_has(world: &mut HttpWorld, step: &Step) {
    let table = step.table.as_ref().expect("a table of projects");
    let projects = last_json(world)["projects"].as_array().unwrap().clone();
    assert_eq!(projects.len(), table.rows.len() - 1);
    for (project, row) in projects.iter().zip(table.rows.iter().skip(1)) {
        assert_eq!(project["project_id"], world.projects[&row[0]].as_str());
        assert_eq!(project["key"], row[0]);
        assert_eq!(project["name"], row[1]);
        assert_eq!(project["members"].to_string(), row[2]);
        let admin = account_id_text(world, &row[3]).await;
        assert_eq!(project["admins"], serde_json::json!([admin]));
        assert_eq!(project["role"].as_str().unwrap_or_default(), row[4]);
    }
}
