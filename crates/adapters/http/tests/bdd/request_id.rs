//! The identifier of each request and the error format (E19-2, D64).

use std::net::{IpAddr, SocketAddr};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::HOST;
use axum::http::{Method, Request};
use ceiba_http::API_PREFIX;
use cucumber::{then, when};

use crate::logs::{records, request_line, request_lines, security_event};
use crate::steps::{SERVER_HOST, answer_of, header_of, last, request_line as parse_line};
use crate::{Answer, HttpWorld};

/// The identifier of an answer, from its `X-Request-Id`.
fn request_id(answer: &Answer) -> &str {
    header_of(answer, "x-request-id")
        .unwrap_or_else(|| panic!("no X-Request-Id in {:?}", answer.headers))
}

/// 32 lowercase hexadecimal characters: a W3C `trace-id`, which is never
/// all zeros.
fn is_trace_id(text: &str) -> bool {
    text.len() == 32
        && text
            .chars()
            .all(|character| matches!(character, '0'..='9' | 'a'..='f'))
        && text.chars().any(|character| character != '0')
}

#[when("un navegador sin sesión pregunta quién soy dos veces")]
async fn anonymous_asks_twice(world: &mut HttpWorld) {
    world.simultaneous.clear();
    for _ in 0..2 {
        let request = Request::builder()
            .method(Method::GET)
            .uri(format!("{API_PREFIX}/me"))
            .header(HOST, SERVER_HOST)
            .body(Body::empty())
            .unwrap();
        let answer = answer_of(&world.app, request).await;
        world.simultaneous.push(answer);
    }
}

#[when(expr = "un navegador envía {string} con la cabecera {string} {string}")]
async fn sends_with_header(world: &mut HttpWorld, line: String, name: String, value: String) {
    let (method, path) = parse_line(&line);
    let address: IpAddr = "192.0.2.10".parse().unwrap();
    let request = Request::builder()
        .method(method)
        .uri(format!("{API_PREFIX}{path}"))
        .header(HOST, SERVER_HOST)
        .header(name, value)
        .extension(ConnectInfo(SocketAddr::new(address, 50_000)))
        .body(Body::empty())
        .unwrap();
    world.last = Some(answer_of(&world.app, request).await);
}

#[then("la respuesta trae un identificador de petición")]
async fn answer_has_request_id(world: &mut HttpWorld) {
    let id = request_id(last(world));
    assert!(is_trace_id(id), "{id:?} is not a W3C trace-id");
}

#[then("las dos respuestas traen identificadores distintos")]
async fn two_answers_have_different_ids(world: &mut HttpWorld) {
    let [first, second] = world.simultaneous.as_slice() else {
        panic!("expected two answers, got {:?}", world.simultaneous);
    };
    let (first, second) = (request_id(first), request_id(second));
    assert!(is_trace_id(first) && is_trace_id(second));
    assert_ne!(first, second);
}

#[then(expr = "el identificador de la respuesta no es {string}")]
async fn request_id_is_not(world: &mut HttpWorld, other: String) {
    assert_ne!(request_id(last(world)), other);
}

#[then("el error dice el identificador de la respuesta")]
async fn error_says_request_id(world: &mut HttpWorld) {
    let answer = last(world);
    let body = answer
        .json
        .as_ref()
        .unwrap_or_else(|| panic!("{}", answer.text));
    assert_eq!(body["request_id"], request_id(answer), "{}", answer.text);
}

#[then("la línea de la petición dice el identificador de la respuesta")]
async fn request_line_says_request_id(world: &mut HttpWorld) {
    let id = request_id(last(world)).to_owned();
    assert_eq!(request_line(world).field("trace_id"), Some(id.as_str()));
}

#[then("todos los registros de la petición dicen el identificador de la respuesta")]
async fn every_record_says_request_id(world: &mut HttpWorld) {
    let id = request_id(last(world)).to_owned();
    // The records of the last request: from its own line backwards, up to
    // the line of the one before.
    let previous = request_lines(world).len().saturating_sub(1);
    let all = records(world);
    let lines_seen = all
        .iter()
        .enumerate()
        .filter(|(_, record)| {
            record.field("http.response.status_code").is_some()
                && record.field("event.name").is_none()
        })
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    let start = if previous == 0 {
        0
    } else {
        lines_seen[previous - 1] + 1
    };
    let own = &all[start..];
    assert!(!own.is_empty());
    for record in own {
        assert_eq!(record.field("trace_id"), Some(id.as_str()), "{record:?}");
    }
}

#[then(expr = "el aviso {string} dice el identificador de la respuesta")]
async fn security_event_says_request_id(world: &mut HttpWorld, name: String) {
    let id = request_id(last(world)).to_owned();
    assert_eq!(
        security_event(world, &name).field("trace_id"),
        Some(id.as_str())
    );
}

#[then(expr = "la página puede leer la cabecera {string}")]
async fn page_can_read_header(world: &mut HttpWorld, name: String) {
    let exposed = header_of(last(world), "access-control-expose-headers").unwrap_or_default();
    assert!(
        exposed
            .split(',')
            .any(|header| header.trim().eq_ignore_ascii_case(&name)),
        "{exposed:?}"
    );
}

#[then(expr = "la respuesta es de tipo {string}")]
async fn answer_is_of_type(world: &mut HttpWorld, content_type: String) {
    assert_eq!(
        header_of(last(world), "content-type"),
        Some(content_type.as_str())
    );
}

#[then(expr = "el error dice {string} {string}")]
async fn error_says_text(world: &mut HttpWorld, member: String, value: String) {
    let answer = last(world);
    let body = answer
        .json
        .as_ref()
        .unwrap_or_else(|| panic!("{}", answer.text));
    assert_eq!(body[&member], value.as_str(), "{}", answer.text);
}

#[then(expr = "el error dice {string} {int}")]
async fn error_says_number(world: &mut HttpWorld, member: String, value: u16) {
    let answer = last(world);
    let body = answer
        .json
        .as_ref()
        .unwrap_or_else(|| panic!("{}", answer.text));
    assert_eq!(body[&member], value, "{}", answer.text);
}

#[then(expr = "el error no dice {string}")]
async fn error_does_not_say(world: &mut HttpWorld, member: String) {
    let answer = last(world);
    let body = answer
        .json
        .as_ref()
        .unwrap_or_else(|| panic!("{}", answer.text));
    assert!(body.get(&member).is_none(), "{}", answer.text);
}
