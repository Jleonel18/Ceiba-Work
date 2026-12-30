//! Step definitions of joining another organization (E18-2, D105).

use axum::http::Method;
use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::domain::{AccountId, Organization, OrganizationId, OrganizationName, TeamCode};
use ceiba_kernel::{Clock, Id};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::json;

use crate::HttpWorld;
use crate::steps::{Call, last_json, send, send_from};

fn join(code: &str) -> Call<'static> {
    Call::new(Method::POST, "/organizations/join".to_owned())
        .with_body(json!({ "team_code": code }))
}

/// Stored behind the ports: nothing founds a second organization yet
/// (E18-1).
#[given(expr = "que en el servidor existe también la organización {string} con el código {string}")]
async fn another_organization(world: &mut HttpWorld, name: String, code: String) {
    let now = world.ports.clock.now();
    let (organization, owner, _) = Organization::found(
        OrganizationId::new(Id::new_v7(now)),
        Id::new_v7(now),
        OrganizationName::new(&name).unwrap(),
        TeamCode::parse(&code).unwrap(),
        AccountId::new(Id::new_v7(now)),
        now,
    );
    world
        .ports
        .organizations
        .insert_directly(&organization, &[owner]);
}

#[when(expr = "el navegador {string} se une a una organización con el código {string}")]
async fn joins(world: &mut HttpWorld, username: String, code: String) {
    world.last = Some(send_from(world, &username, join(&code)).await);
}

#[when(expr = "un navegador sin sesión se une a una organización con el código {string}")]
async fn joins_without_session(world: &mut HttpWorld, code: String) {
    world.last = Some(send(&world.app, join(&code)).await);
}

#[then(expr = "la respuesta trae la organización {string}")]
async fn answer_names(world: &mut HttpWorld, name: String) {
    assert_eq!(last_json(world)["name"], name);
    let id = last_json(world)["organization_id"].as_str().unwrap();
    assert!(id.parse::<Id>().is_ok(), "{id}");
}

#[then(expr = "el navegador {string} ve estas organizaciones suyas:")]
async fn sees(world: &mut HttpWorld, username: String, step: &Step) {
    let call = Call::new(Method::GET, "/me".to_owned());
    let answer = send_from(world, &username, call).await;
    let mine: Vec<Vec<String>> = answer.json.unwrap()["organizations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|mine| {
            ["name", "role"]
                .map(|key| mine[key].as_str().unwrap().to_owned())
                .to_vec()
        })
        .collect();
    let table = step.table.as_ref().expect("a table of organizations");
    assert_eq!(mine, table.rows[1..]);
}

#[then(expr = "{string} puede crear un proyecto en {string}")]
async fn can_create_a_project(world: &mut HttpWorld, username: String, name: String) {
    let code = TeamCode::parse("BBBB-CCCC-DDDD").unwrap();
    let organizations = &world.ports.organizations;
    let other = organizations
        .find_by_team_code(&code)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(other.name().as_str(), name);
    let path = format!("/organizations/{}/projects", other.id().as_id());
    let call = Call::new(Method::POST, path)
        .with_body(json!({ "name": "Web", "key": "WEB", "template": "scrum" }));
    let answer = send_from(world, &username, call).await;
    assert_eq!(answer.status, 201);
}
