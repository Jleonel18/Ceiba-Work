//! Step definitions of the routes that transfer the ownership (E18-5, D102).

use std::time::Duration;

use axum::http::Method;
use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::domain::OrganizationId;
use ceiba_kernel::Id;
use cucumber::{then, when};
use serde_json::json;

use crate::HttpWorld;
use crate::steps::{Call, last_json, organization, send, send_from, token_of};

fn path(world: &HttpWorld, rest: &str) -> String {
    format!(
        "/organizations/{}/ownership-transfer{rest}",
        organization(world)
    )
}

/// The path of the transfer stored now, or of one that does not exist.
async fn stored_path(world: &HttpWorld, rest: &str) -> String {
    let stored = world
        .ports
        .organizations
        .find_ownership_transfer(
            organization(world)
                .parse()
                .map(OrganizationId::new)
                .unwrap(),
        )
        .await
        .unwrap();
    let id = stored.map_or(Id::NIL, |transfer| transfer.id().as_id());
    path(world, &format!("/{id}{rest}"))
}

#[when(expr = "el navegador {string} ofrece la propiedad a {string}")]
async fn offers(world: &mut HttpWorld, name: String, username: String) {
    let call = Call::new(Method::POST, path(world, "")).with_body(json!({ "username": username }));
    world.last = Some(send_from(world, &name, call).await);
}

#[when(expr = "el navegador {string} envía una oferta de la propiedad sin la persona")]
async fn offers_to_nobody(world: &mut HttpWorld, name: String) {
    let call = Call::new(Method::POST, path(world, "")).with_body(json!({}));
    world.last = Some(send_from(world, &name, call).await);
}

#[when(expr = "el navegador {string} consulta la transferencia de la propiedad")]
async fn views(world: &mut HttpWorld, name: String) {
    let call = Call::new(Method::GET, path(world, ""));
    world.last = Some(send_from(world, &name, call).await);
}

#[when(expr = "el navegador {string} cancela la transferencia de la propiedad")]
async fn cancels(world: &mut HttpWorld, name: String) {
    let call = Call::new(Method::DELETE, stored_path(world, "").await);
    world.last = Some(send_from(world, &name, call).await);
}

#[when(expr = "el navegador {string} acepta la propiedad")]
async fn accepts(world: &mut HttpWorld, name: String) {
    let call = Call::new(Method::POST, stored_path(world, "/acceptance").await);
    world.last = Some(send_from(world, &name, call).await);
}

#[when(expr = "el navegador {string} rechaza la propiedad")]
async fn rejects(world: &mut HttpWorld, name: String) {
    let call = Call::new(Method::POST, stored_path(world, "/rejection").await);
    world.last = Some(send_from(world, &name, call).await);
}

#[when("esa transferencia sigue a la vista en otra ventana")]
async fn keeps_it_in_view(world: &mut HttpWorld) {
    world.seen_transfer = Some(stored_path(world, "").await);
}

/// The route of a transfer that is not the pending one any more.
#[when(expr = "el navegador {string} pide {word} sobre la transferencia que tenía a la vista")]
async fn acts_on_the_seen_one(world: &mut HttpWorld, name: String, request: String) {
    let seen = world.seen_transfer.clone().expect("a transfer was seen");
    act(world, &name, &request, seen).await;
}

#[when(
    expr = "el navegador {string} pide {word} sobre una transferencia con un identificador mal formado"
)]
async fn acts_on_a_malformed_one(world: &mut HttpWorld, name: String, request: String) {
    let malformed = path(world, "/no-es-un-uuid");
    act(world, &name, &request, malformed).await;
}

async fn act(world: &mut HttpWorld, name: &str, request: &str, transfer: String) {
    let (method, path) = match request {
        "cancelar" => (Method::DELETE, transfer),
        "aceptar" => (Method::POST, format!("{transfer}/acceptance")),
        "rechazar" => (Method::POST, format!("{transfer}/rejection")),
        other => panic!("unknown request {other:?}"),
    };
    world.last = Some(send_from(world, name, Call::new(method, path)).await);
}

#[when(
    expr = "el navegador {string} acepta la propiedad a la vez que el navegador {string} la cancela"
)]
async fn accepts_while_cancelled(world: &mut HttpWorld, accepting: String, cancelling: String) {
    let accepting = token_of(world, &accepting);
    let cancelling = token_of(world, &cancelling);
    let accept = stored_path(world, "/acceptance").await;
    let cancel = stored_path(world, "").await;
    let (acceptance, cancellation) = tokio::join!(
        send(
            &world.app,
            Call::new(Method::POST, accept).with_cookie(&accepting)
        ),
        send(
            &world.app,
            Call::new(Method::DELETE, cancel).with_cookie(&cancelling)
        ),
    );
    world.simultaneous = vec![acceptance, cancellation];
}

/// Refused as a change made meanwhile, as nothing to act on, or as no longer
/// allowed: it depends on how far the other one had got.
#[then(expr = "la otra respuesta no es {int}")]
async fn the_other_answer_is_not(world: &mut HttpWorld, status: u16) {
    let others: Vec<u16> = world
        .simultaneous
        .iter()
        .map(|answer| answer.status)
        .filter(|other| *other != status)
        .collect();
    assert_eq!(others.len(), 1, "{:?}", world.simultaneous);
    assert!([403, 404, 409].contains(&others[0]), "{others:?}");
}

#[when(expr = "pasan {int} días en el servidor")]
async fn days_go_by(world: &mut HttpWorld, days: u64) {
    world
        .ports
        .clock
        .advance(Duration::from_secs(days * 24 * 60 * 60));
}

#[then(expr = "la respuesta trae la transferencia de {string} a {string} que vence el {string}")]
async fn answer_brings_the_transfer(
    world: &mut HttpWorld,
    offered_by: String,
    recipient: String,
    expires_at: String,
) {
    // Its identifier names it when it is answered.
    let path = stored_path(world, "").await;
    let id = path.rsplit('/').next();
    assert_eq!(
        *last_json(world),
        json!({ "transfer": {
            "id": id,
            "offered_by": offered_by,
            "recipient": recipient,
            "expires_at": expires_at,
        } })
    );
}

#[then("la respuesta dice que no hay transferencia")]
async fn answer_says_there_is_none(world: &mut HttpWorld) {
    assert_eq!(world.last.as_ref().unwrap().status, 200);
    assert_eq!(*last_json(world), json!({ "transfer": null }));
}
