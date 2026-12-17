//! Acceptance steps for the Prometheus metrics endpoint (D65).

use std::collections::BTreeMap;

use axum::http::Method;
use ceiba_http::{HttpConfig, MetricsToken};
use cucumber::{given, then, when};

use crate::logs::security_event;
use crate::steps::{Call, last, send};
use crate::{Answer, HttpWorld};

const METRICS_PATH: &str = "/metrics";

#[given(expr = "que el token de métricas es {string}")]
async fn metrics_token_is(world: &mut HttpWorld, token: String) {
    let token = MetricsToken::new(token).expect("the scenario token meets the production rule");
    let config = HttpConfig {
        metrics_token: Some(token),
        ..world.config.clone()
    };
    world.reconfigure(config);
}

#[given("un servidor sin token de métricas")]
async fn server_without_metrics_token(world: &mut HttpWorld) {
    let config = HttpConfig {
        metrics_token: None,
        ..world.config.clone()
    };
    world.reconfigure(config);
}

#[when(expr = "el monitor pide las métricas con el token {string}")]
async fn monitor_requests_metrics_with_token(world: &mut HttpWorld, token: String) {
    request_metrics(world, Some(format!("Bearer {token}"))).await;
}

#[when("el monitor pide las métricas sin token")]
async fn monitor_requests_metrics_without_token(world: &mut HttpWorld) {
    request_metrics(world, None).await;
}

#[when(expr = "el monitor pide las métricas con la cabecera Authorization {string}")]
async fn monitor_requests_metrics_with_header(world: &mut HttpWorld, header: String) {
    request_metrics(world, Some(header)).await;
}

#[when(expr = "el monitor pide {int} veces las métricas con el token {string}")]
async fn monitor_requests_metrics_many_times(world: &mut HttpWorld, count: usize, token: String) {
    world.simultaneous.clear();
    for _ in 0..count {
        let answer = send_metrics(&world.app, Some(&format!("Bearer {token}"))).await;
        world.simultaneous.push(answer);
    }
}

async fn request_metrics(world: &mut HttpWorld, authorization: Option<String>) {
    world.last = Some(send_metrics(&world.app, authorization.as_deref()).await);
}

async fn send_metrics(app: &axum::Router, authorization: Option<&str>) -> Answer {
    send(
        app,
        Call::new(Method::GET, METRICS_PATH).with_authorization(authorization),
    )
    .await
}

#[then("el servidor responde 200 con métricas de Prometheus")]
async fn server_answers_prometheus_metrics(world: &mut HttpWorld) {
    let answer = last(world);
    assert_eq!(answer.status, 200, "{}", answer.text);
    assert_eq!(
        answer
            .headers
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
        Some("text/plain; version=0.0.4; charset=utf-8")
    );
    assert!(answer.text.ends_with('\n'), "{:?}", answer.text);
}

#[then(expr = "la respuesta pide autenticación {string}")]
async fn answer_challenges_for_metrics(world: &mut HttpWorld, challenge: String) {
    assert_eq!(
        last(world)
            .headers
            .get("www-authenticate")
            .and_then(|value| value.to_str().ok()),
        Some(challenge.as_str())
    );
}

#[then(expr = "se registra el evento de seguridad {string} con la dirección del cliente")]
async fn metrics_refusal_has_client_address(world: &mut HttpWorld, event_name: String) {
    let event = security_event(world, &event_name);
    assert_eq!(
        event.field("client.address"),
        Some("192.0.2.10"),
        "{event:?}"
    );
}

#[then(
    regex = r#"^las métricas cuentan (\d+) petici(?:ón|ones) "([^"]+)" a "([^"]+)" con estado (\d+)$"#
)]
async fn metrics_count_route(
    world: &mut HttpWorld,
    count: u64,
    method: String,
    route: String,
    status: u16,
) {
    assert_series_count(last(world), count, &method, Some(&route), status);
}

#[then(
    regex = r#"^las métricas cuentan (\d+) petici(?:ón|ones) "([^"]+)" sin ruta con estado (\d+)$"#
)]
async fn metrics_count_without_route(
    world: &mut HttpWorld,
    count: u64,
    method: String,
    status: u16,
) {
    assert_series_count(last(world), count, &method, None, status);
}

fn assert_series_count(
    answer: &Answer,
    count: u64,
    method: &str,
    route: Option<&str>,
    status: u16,
) {
    let status = status.to_string();
    let mut expected = BTreeMap::from([
        ("http_request_method", method),
        ("http_response_status_code", status.as_str()),
    ]);
    if let Some(route) = route {
        expected.insert("http_route", route);
    }
    let actual = metric_value(
        &answer.text,
        "http_server_request_duration_seconds_count",
        &expected,
    )
    .unwrap_or_else(|| panic!("no matching histogram count in:\n{}", answer.text));
    assert_eq!(actual, count.to_string(), "{}", answer.text);
}

#[then(expr = "las métricas tienen los cubos de tiempo de esa serie, de 0.005 a +Inf")]
async fn metrics_have_all_buckets(world: &mut HttpWorld) {
    const BOUNDS: [&str; 15] = [
        "0.005", "0.01", "0.025", "0.05", "0.075", "0.1", "0.25", "0.5", "0.75", "1", "2.5", "5",
        "7.5", "10", "+Inf",
    ];
    let answer = last(world);
    let expected = BTreeMap::from([
        ("http_request_method".to_owned(), "GET".to_owned()),
        ("http_response_status_code".to_owned(), "200".to_owned()),
        ("http_route".to_owned(), "/api/v1/me".to_owned()),
    ]);
    let buckets: Vec<_> = answer
        .text
        .lines()
        .filter_map(|line| {
            let (labels, value) =
                metric_labels_and_value(line, "http_server_request_duration_seconds_bucket")?;
            let bound = labels.get("le")?.clone();
            let mut labels = labels;
            labels.remove("le");
            (labels == expected).then(|| (bound, value.parse::<u64>().unwrap()))
        })
        .collect();
    assert_eq!(
        buckets
            .iter()
            .map(|(bound, _)| bound.as_str())
            .collect::<Vec<_>>(),
        BOUNDS
    );
    assert!(
        buckets.windows(2).all(|pair| pair[0].1 <= pair[1].1),
        "{buckets:?}"
    );
}

#[then("las métricas dicen que hay 1 petición en curso")]
async fn metrics_say_one_request_is_active(world: &mut HttpWorld) {
    assert!(
        last(world)
            .text
            .lines()
            .any(|line| line == "http_server_active_requests 1"),
        "{}",
        last(world).text
    );
}

#[then(expr = "las métricas no contienen {string}")]
async fn metrics_do_not_reveal_route(world: &mut HttpWorld, secret_path: String) {
    assert!(
        !last(world).text.contains(&secret_path),
        "{}",
        last(world).text
    );
}

fn metric_value(
    body: &str,
    metric: &str,
    expected_labels: &BTreeMap<&str, &str>,
) -> Option<String> {
    body.lines().find_map(|line| {
        let (labels, value) = metric_labels_and_value(line, metric)?;
        (labels.iter().all(|(name, value)| {
            expected_labels.get(name.as_str()) == Some(&value.as_str())
                && expected_labels.len() == labels.len()
        }))
        .then_some(value)
    })
}

fn metric_labels_and_value(line: &str, metric: &str) -> Option<(BTreeMap<String, String>, String)> {
    let rest = line.strip_prefix(metric)?;
    let rest = rest.strip_prefix('{')?;
    let (label_text, value) = rest.split_once("} ")?;
    let labels = label_text
        .split(',')
        .filter_map(|label| {
            let (name, value) = label.split_once('=')?;
            let value = value.strip_prefix('"')?.strip_suffix('"')?;
            Some((name.to_owned(), value.to_owned()))
        })
        .collect();
    Some((labels, value.to_owned()))
}
