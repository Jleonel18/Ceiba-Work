//! Step definitions: the glue between the Gherkin sentences (Spanish) and
//! real HTTP requests to the router.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, HOST, ORIGIN, SET_COOKIE};
use axum::http::{Method, Request};
use ceiba_http::API_PREFIX;
use ceiba_identity::application::ports::{
    AccountRepository, OrganizationRepository, SaveMemberOutcome, SaveOutcome as AccountSaveOutcome,
};
use ceiba_identity::domain::{
    Account, AccountId, OrganizationId, OrganizationMember, OrganizationRole, TeamCode, Username,
};
use ceiba_issues::domain::Rank;
use ceiba_kernel::{Clock, Id, IdGenerator, Language, Timestamp};
use ceiba_planning::application::ports::SprintRepository;
use ceiba_planning::domain::{
    AccountId as PlanningAccountId, OrganizationId as PlanningOrganizationId,
    ProjectId as PlanningProjectId, Sprint, SprintDate, SprintEvent, SprintId, SprintName,
    SprintState,
};
use ceiba_projects::domain::{ProjectCode, ProjectEvent};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::support::STORAGE_FAILURE;
use crate::{Answer, Browser, DeviceCookie, HttpWorld};

/// The password of the accounts the scenarios create in passing.
pub(crate) const PASSWORD: &str = "Clave-de-Prueba";

/// The host the requests are sent to: the server's own origin.
pub(crate) const SERVER_HOST: &str = "ceiba.example";

/// The address requests come from when the scenario does not name one.
const DEFAULT_ADDRESS: &str = "192.0.2.10";

/// The email of a scenario that does not care about it: one per username.
fn default_email(username: &str) -> String {
    format!("{username}@ejemplo.com")
}

/// Reads an instant written as in the scenarios: `2026-11-16T15:00:00Z`.
fn instant(text: &str) -> Timestamp {
    Timestamp::parse_rfc3339(text).unwrap()
}

// ---------------------------------------------------------------------------
// Sending requests
// ---------------------------------------------------------------------------

/// One request to the API, as a browser would send it.
#[derive(Default)]
pub(crate) struct Call<'a> {
    method: Method,
    /// Below the API prefix: `/sessions`.
    path: String,
    cookie: Option<&'a str>,
    /// The mark of known device the browser sends (E1-11).
    device: Option<&'a str>,
    origin: Option<&'a str>,
    pub(crate) authorization: Option<&'a str>,
    body: Option<Value>,
    /// A body sent as it is, with a JSON content type.
    raw_body: Option<String>,
    /// The address of the connection; [`DEFAULT_ADDRESS`] when not set.
    address: Option<IpAddr>,
}

impl<'a> Call<'a> {
    pub(crate) fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            ..Self::default()
        }
    }

    pub(crate) fn with_authorization(mut self, authorization: Option<&'a str>) -> Self {
        self.authorization = authorization;
        self
    }

    pub(crate) fn with_cookie(mut self, cookie: &'a str) -> Self {
        self.cookie = Some(cookie);
        self
    }

    pub(crate) fn with_body(mut self, body: Value) -> Self {
        self.body = Some(body);
        self
    }
}

pub(crate) async fn send(app: &Router, call: Call<'_>) -> Answer {
    let mut request = Request::builder()
        .method(call.method)
        .uri(format!("{API_PREFIX}{}", call.path))
        .header(HOST, SERVER_HOST);
    let mut cookies = Vec::new();
    if let Some(cookie) = call.cookie {
        cookies.push(format!("ceiba_session={cookie}"));
    }
    if let Some(device) = call.device {
        cookies.push(format!("ceiba_device={device}"));
    }
    if !cookies.is_empty() {
        request = request.header(COOKIE, format!("theme=dark; {}", cookies.join("; ")));
    }
    if let Some(origin) = call.origin {
        request = request.header(ORIGIN, origin);
    }
    if let Some(authorization) = call.authorization {
        request = request.header("authorization", authorization);
    }
    let body = match (call.body, call.raw_body) {
        (Some(body), _) => {
            request = request.header(CONTENT_TYPE, "application/json");
            Body::from(body.to_string())
        }
        (None, Some(raw)) => {
            request = request.header(CONTENT_TYPE, "application/json");
            Body::from(raw)
        }
        (None, None) => Body::empty(),
    };
    let address = call
        .address
        .unwrap_or_else(|| DEFAULT_ADDRESS.parse().unwrap());
    // What `into_make_service_with_connect_info` puts in every request of a
    // real server.
    let request = request
        .extension(ConnectInfo(SocketAddr::new(address, 50_000)))
        .body(body)
        .unwrap();
    answer_of(app, request).await
}

/// Sends a request built by hand and reads the whole answer.
pub(crate) async fn answer_of(app: &Router, request: Request<Body>) -> Answer {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    let json = serde_json::from_str(&text).ok();
    Answer {
        status,
        headers,
        text,
        json,
    }
}

/// The value of the session cookie a response sets: `Some("")` when it
/// tells the browser to delete it.
fn set_session_cookie(answer: &Answer) -> Option<String> {
    answer
        .headers
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|cookie| cookie.strip_prefix("ceiba_session="))
        .map(|rest| rest.split(';').next().unwrap_or_default().to_owned())
}

/// The whole `Set-Cookie` header of the session cookie.
fn session_cookie_header(answer: &Answer) -> String {
    answer
        .headers
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|cookie| cookie.starts_with("ceiba_session="))
        .expect("a session cookie was set")
        .to_owned()
}

/// The whole `Set-Cookie` header of the device cookie, if the answer sets
/// it.
fn device_cookie_header(answer: &Answer) -> Option<String> {
    answer
        .headers
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|cookie| cookie.starts_with("ceiba_device="))
        .map(str::to_owned)
}

/// The attributes of a `Set-Cookie` header, the name and value first.
fn cookie_attributes(header: &str) -> Vec<&str> {
    header.split(';').map(str::trim).collect()
}

fn browser<'w>(world: &'w mut HttpWorld, name: &str) -> &'w mut Browser {
    world.browsers.entry(name.to_owned()).or_default()
}

/// What a browser does with the cookies of an answer.
fn keep_cookies(browser: &mut Browser, answer: &Answer) {
    match set_session_cookie(answer) {
        Some(token) if token.is_empty() => browser.cookie_deleted = true,
        Some(token) => {
            browser.token = Some(token);
            browser.cookie_deleted = false;
        }
        None => {}
    }
    if let Some(header) = device_cookie_header(answer) {
        let attributes = cookie_attributes(&header);
        let value = attributes[0].trim_start_matches("ceiba_device=");
        if value.is_empty() || attributes.contains(&"Max-Age=0") {
            browser.device = None;
        } else {
            // A cookie with no `Path` gets the directory of the request; the
            // server always sets one, so the root is only a fallback.
            let path = attributes
                .iter()
                .find_map(|attribute| attribute.strip_prefix("Path="))
                .unwrap_or("/");
            browser.device = Some(DeviceCookie {
                value: value.to_owned(),
                path: path.to_owned(),
            });
        }
    }
}

/// Sends a request from a named browser, with its cookie, and keeps the
/// cookies of the answer.
pub(crate) async fn send_from(world: &mut HttpWorld, name: &str, call: Call<'_>) -> Answer {
    let cookie = browser(world, name).cookie().map(str::to_owned);
    let full_path = format!("{API_PREFIX}{}", call.path);
    let full_path = full_path.split('?').next().unwrap_or_default();
    let device = browser(world, name)
        .device_cookie_for(full_path)
        .map(str::to_owned);
    let address = call.address.or(browser(world, name).address);
    // A new `Call` whose borrows only need to live for this request, rather
    // than tying the browser's cookie to the lifetime of the one received.
    let call = Call {
        cookie: cookie.as_deref(),
        device: device.as_deref(),
        address,
        ..call
    };
    let answer = send(&world.app, call).await;
    keep_cookies(browser(world, name), &answer);
    answer
}

pub(crate) fn last(world: &HttpWorld) -> &Answer {
    world.last.as_ref().expect("a request was sent")
}

pub(crate) fn last_json(world: &HttpWorld) -> &Value {
    let answer = last(world);
    answer
        .json
        .as_ref()
        .unwrap_or_else(|| panic!("the body is not JSON: {:?}", answer.text))
}

fn error_code(answer: &Answer) -> Option<&str> {
    answer.json.as_ref()?.get("code")?.as_str()
}

pub(crate) fn organization(world: &HttpWorld) -> String {
    world
        .organization
        .clone()
        .expect("an organization was founded")
}

async fn find_account(world: &HttpWorld, username: &str) -> Option<Account> {
    let username = Username::new(username).ok()?;
    world
        .ports
        .accounts
        .inner
        .find_by_username(&username)
        .await
        .unwrap()
}

pub(crate) async fn account_named(world: &HttpWorld, username: &str) -> Account {
    find_account(world, username)
        .await
        .unwrap_or_else(|| panic!("no account with username {username:?}"))
}

// ---------------------------------------------------------------------------
// The requests of the scenarios
// ---------------------------------------------------------------------------

fn found_call(
    username: &str,
    email: &str,
    password: &str,
    organization_name: &str,
) -> Call<'static> {
    Call {
        body: Some(json!({
            "username": username,
            "email": email,
            "password": password,
            "organization_name": organization_name,
        })),
        ..Call::new(Method::POST, "/organizations")
    }
}

fn register_call(team_code: &str, username: &str) -> Call<'static> {
    Call {
        body: Some(json!({
            "team_code": team_code,
            "username": username,
            "email": default_email(username),
            "password": PASSWORD,
        })),
        ..Call::new(Method::POST, "/accounts")
    }
}

fn log_in_call(username: &str, password: &str, device: Option<&str>) -> Call<'static> {
    let mut body = json!({ "username": username, "password": password });
    if let Some(device) = device {
        body["device"] = json!(device);
    }
    Call {
        body: Some(body),
        ..Call::new(Method::POST, "/sessions")
    }
}

/// Founds the organization and remembers it, as the scenario's.
async fn found(world: &mut HttpWorld, username: &str, organization_name: &str) -> Answer {
    let call = found_call(
        username,
        &default_email(username),
        PASSWORD,
        organization_name,
    );
    let answer = send(&world.app, call).await;
    if answer.status == 201 {
        let id = answer.json.as_ref().unwrap()["organization_id"]
            .as_str()
            .unwrap()
            .to_owned();
        world.organization = Some(id);
    }
    answer
}

async fn log_in_from(world: &mut HttpWorld, username: &str, device: &str) -> Answer {
    log_in_from_with(world, username, device, PASSWORD).await
}

async fn log_in_from_with(
    world: &mut HttpWorld,
    username: &str,
    device: &str,
    password: &str,
) -> Answer {
    let answer = send_from(world, device, log_in_call(username, password, Some(device))).await;
    if answer.status == 201 {
        let session_id = answer.json.as_ref().unwrap()["session_id"]
            .as_str()
            .unwrap()
            .to_owned();
        browser(world, device).session_id = Some(session_id);
    }
    answer
}

/// Whether `token` still opens a session: asks who it is with it.
async fn token_works(world: &HttpWorld, token: &str) -> bool {
    let call = Call {
        cookie: Some(token),
        ..Call::new(Method::GET, "/me")
    };
    let answer = send(&world.app, call).await;
    match answer.status {
        200 => true,
        401 => false,
        other => panic!("unexpected answer {other}: {}", answer.text),
    }
}

pub(crate) fn token_of(world: &HttpWorld, name: &str) -> String {
    world
        .browsers
        .get(name)
        .and_then(|browser| browser.token.clone())
        .unwrap_or_else(|| panic!("the browser {name:?} never got a session cookie"))
}

fn session_of(world: &HttpWorld, name: &str) -> String {
    world
        .browsers
        .get(name)
        .and_then(|browser| browser.session_id.clone())
        .unwrap_or_else(|| panic!("the browser {name:?} never started a session"))
}

// ---------------------------------------------------------------------------
// Background
// ---------------------------------------------------------------------------

#[given("un servidor recién instalado")]
async fn fresh_server(world: &mut HttpWorld) {
    assert_eq!(world.ports.accounts.inner.account_count(), 0);
    assert_eq!(world.ports.organizations.organization_count(), 0);
}

#[given(expr = "que el reloj del servidor marca {string}")]
async fn server_clock_shows(world: &mut HttpWorld, now: String) {
    world.ports.clock.set(instant(&now));
}

#[given(expr = "que el próximo código del equipo generado es {string}")]
async fn next_generated_team_code(world: &mut HttpWorld, team_code: String) {
    world
        .ports
        .team_codes
        .queue(TeamCode::parse(&team_code).unwrap());
}

// ---------------------------------------------------------------------------
// Answers
// ---------------------------------------------------------------------------

#[then(expr = "el servidor responde {int}")]
async fn server_answers(world: &mut HttpWorld, status: u16) {
    let answer = last(world);
    assert_eq!(answer.status, status, "{}", answer.text);
}

#[then(expr = "el servidor responde {int} con el error {string}")]
async fn server_answers_error(world: &mut HttpWorld, status: u16, code: String) {
    assert_problem(last(world), status, &code);
}

/// An error in the format of RFC 9457 (D64): `about:blank`, the status's
/// standard phrase, the status, the stable code and the identifier of the
/// request, the same one as in `X-Request-Id`.
pub(crate) fn assert_problem(answer: &Answer, status: u16, code: &str) {
    assert_eq!(answer.status, status, "{}", answer.text);
    assert_eq!(
        header_of(answer, "content-type"),
        Some("application/problem+json"),
        "{:?}",
        answer.headers
    );
    let request_id = header_of(answer, "x-request-id")
        .unwrap_or_else(|| panic!("no X-Request-Id in {:?}", answer.headers));
    let title = axum::http::StatusCode::from_u16(status)
        .unwrap()
        .canonical_reason()
        .unwrap();
    assert_eq!(
        answer.json,
        Some(json!({
            "type": "about:blank",
            "title": title,
            "status": status,
            "code": code,
            "request_id": request_id,
        })),
        "{}",
        answer.text
    );
}

#[then(expr = "una de las dos respuestas es {int}")]
async fn one_of_two_answers_is(world: &mut HttpWorld, status: u16) {
    assert_eq!(world.simultaneous.len(), 2);
    let matching = world
        .simultaneous
        .iter()
        .filter(|answer| answer.status == status)
        .count();
    assert_eq!(matching, 1, "{:?}", world.simultaneous);
}

#[then(regex = r#"^la otra respuesta es (\d+) con el error "([^"]*)"(?: o "([^"]*)")?$"#)]
async fn the_other_answer_is(
    world: &mut HttpWorld,
    status: u16,
    code: String,
    alternative: String,
) {
    let accepted: Vec<&str> = [code.as_str(), alternative.as_str()]
        .into_iter()
        .filter(|code| !code.is_empty())
        .collect();
    let other = world
        .simultaneous
        .iter()
        .find(|answer| answer.status == status)
        .unwrap_or_else(|| panic!("no answer {status}: {:?}", world.simultaneous));
    let code = error_code(other).unwrap_or_default();
    assert!(accepted.contains(&code), "{}", other.text);
}

#[then(expr = "las dos respuestas son {int}")]
async fn both_answers_are(world: &mut HttpWorld, status: u16) {
    assert_eq!(world.simultaneous.len(), 2);
    for answer in &world.simultaneous {
        assert_eq!(answer.status, status, "{}", answer.text);
    }
}

#[then("la respuesta no se puede guardar en caché")]
async fn answer_is_not_cached(world: &mut HttpWorld) {
    let cache_control = last(world).headers.get(CACHE_CONTROL);
    assert_eq!(
        cache_control.and_then(|value| value.to_str().ok()),
        Some("no-store")
    );
}

// ---------------------------------------------------------------------------
// Founding and registering (E1-1, E1-2)
// ---------------------------------------------------------------------------

#[when(expr = "{string} funda la organización {string} desde el navegador")]
async fn founds_from_browser(world: &mut HttpWorld, username: String, name: String) {
    let answer = found(world, &username, &name).await;
    world.last = Some(answer);
}

#[given(expr = "que {string} ya fundó la organización {string}")]
async fn already_founded(world: &mut HttpWorld, username: String, name: String) {
    let answer = found(world, &username, &name).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[when(expr = "{string} y {string} fundan a la vez una organización desde dos navegadores")]
async fn found_at_once(world: &mut HttpWorld, first: String, second: String) {
    let (a, b) = tokio::join!(
        send(
            &world.app,
            found_call(&first, &default_email(&first), PASSWORD, "Ceiba")
        ),
        send(
            &world.app,
            found_call(&second, &default_email(&second), PASSWORD, "Otra")
        ),
    );
    world.simultaneous = vec![a, b];
}

#[when(
    expr = "alguien funda una organización con el nombre de usuario {string}, el correo {string}, la contraseña {string} y el nombre {string}"
)]
async fn founds_with(
    world: &mut HttpWorld,
    username: String,
    email: String,
    password: String,
    name: String,
) {
    let answer = send(&world.app, found_call(&username, &email, &password, &name)).await;
    world.last = Some(answer);
}

#[then("la respuesta trae el identificador de la cuenta y el de la organización")]
async fn answer_has_account_and_organization(world: &mut HttpWorld) {
    let body = last_json(world).clone();
    let account_id: Id = body["account_id"].as_str().unwrap().parse().unwrap();
    let organization_id: Id = body["organization_id"].as_str().unwrap().parse().unwrap();
    let account = world
        .ports
        .accounts
        .inner
        .find_by_id(AccountId::new(account_id))
        .await
        .unwrap();
    assert!(account.is_some(), "no account {account_id}");
    let organization = world
        .ports
        .organizations
        .find_by_id(OrganizationId::new(organization_id))
        .await
        .unwrap();
    assert!(organization.is_some(), "no organization {organization_id}");
}

#[then("la respuesta trae el identificador de la cuenta")]
async fn answer_has_account(world: &mut HttpWorld) {
    let body = last_json(world).clone();
    let account_id: Id = body["account_id"].as_str().unwrap().parse().unwrap();
    let account = world
        .ports
        .accounts
        .inner
        .find_by_id(AccountId::new(account_id))
        .await
        .unwrap();
    assert!(account.is_some(), "no account {account_id}");
}

#[then(expr = "la respuesta no contiene la contraseña de {string}")]
async fn answer_hides_password(world: &mut HttpWorld, username: String) {
    let account = account_named(world, &username).await;
    let text = &last(world).text;
    assert!(!text.contains(PASSWORD), "{text}");
    assert!(
        !text.contains(
            account
                .password_hash()
                .expect("the account has a password")
                .as_str()
        ),
        "{text}"
    );
}

#[when(expr = "{string} se registra desde el navegador con el código del equipo {string}")]
async fn registers_from_browser(world: &mut HttpWorld, username: String, team_code: String) {
    let answer = send(&world.app, register_call(&team_code, &username)).await;
    world.last = Some(answer);
}

#[given(expr = "que {string} ya se registró con el código del equipo {string}")]
async fn already_registered(world: &mut HttpWorld, username: String, team_code: String) {
    let answer = send(&world.app, register_call(&team_code, &username)).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

/// Stores the member's next revision with the new role directly, as
/// identity's scenarios do: scenarios that start with an admin do not care
/// how it was appointed.
#[given(expr = "que {string} es admin de la organización")]
async fn is_admin(world: &mut HttpWorld, username: String) {
    let account_id = account_named(world, &username).await.id();
    let organization_id = OrganizationId::new(organization(world).parse().unwrap());
    let organizations = &world.ports.organizations;
    let member = organizations
        .find_member(organization_id, account_id)
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("{username:?} is not a member"));
    let admin = OrganizationMember::restore(
        member.organization_id(),
        member.account_id(),
        OrganizationRole::Admin,
        member.expelled_at(),
        member.revision() + 1,
        member.admission_revision(),
        member.created_at(),
        world.ports.clock.now(),
    );
    let outcome = organizations.save_member(&admin, None, &[]).await.unwrap();
    assert_eq!(outcome, SaveMemberOutcome::Saved);
}

// ---------------------------------------------------------------------------
// Sessions (E1-3)
// ---------------------------------------------------------------------------

#[when(expr = "{string} inicia sesión desde el navegador {string}")]
async fn logs_in_from(world: &mut HttpWorld, username: String, device: String) {
    let answer = log_in_from(world, &username, &device).await;
    world.last = Some(answer);
}

#[given(expr = "que {string} inició sesión desde el navegador {string}")]
async fn logged_in_from(world: &mut HttpWorld, username: String, device: String) {
    let answer = log_in_from(world, &username, &device).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[when(expr = "{string} intenta iniciar sesión con la contraseña {string}")]
async fn tries_to_log_in(world: &mut HttpWorld, username: String, password: String) {
    let answer = send(&world.app, log_in_call(&username, &password, None)).await;
    world.last = Some(answer);
}

#[then(expr = "{string} puede iniciar sesión con la contraseña {string}")]
async fn can_log_in_with(world: &mut HttpWorld, username: String, password: String) {
    let answer = send(&world.app, log_in_call(&username, &password, None)).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[then(
    expr = "el navegador {string} recibe la cookie de sesión con {string}, {string}, {string} y {string}"
)]
async fn browser_gets_session_cookie(
    world: &mut HttpWorld,
    name: String,
    first: String,
    second: String,
    third: String,
    fourth: String,
) {
    let header = session_cookie_header(last(world));
    let attributes: Vec<&str> = header.split(';').map(str::trim).collect();
    for expected in [&first, &second, &third, &fourth] {
        assert!(
            attributes.contains(&expected.as_str()),
            "{expected:?} missing in {header:?}"
        );
    }
    let token = token_of(world, &name);
    assert!(!token.is_empty());
    assert!(attributes[0].ends_with(&token), "{header:?}");
}

#[then(expr = "la cookie de sesión vence el {string}")]
async fn session_cookie_expires(world: &mut HttpWorld, expiry: String) {
    let header = session_cookie_header(last(world));
    let max_age: u64 = header
        .split(';')
        .map(str::trim)
        .find_map(|attribute| attribute.strip_prefix("Max-Age="))
        .expect("the cookie has a Max-Age")
        .parse()
        .unwrap();
    let expires = world
        .ports
        .clock
        .now()
        .saturating_add(Duration::from_secs(max_age));
    assert_eq!(expires, instant(&expiry));
}

#[then("el cuerpo de la respuesta no contiene el token de la sesión")]
async fn body_hides_token(world: &mut HttpWorld) {
    let answer = last(world);
    let token = set_session_cookie(answer).expect("a session cookie was set");
    assert!(!token.is_empty());
    assert!(!answer.text.contains(&token), "{}", answer.text);
}

#[then("el navegador no recibe ninguna cookie de sesión")]
async fn browser_gets_no_cookie(world: &mut HttpWorld) {
    let answer = last(world);
    assert_eq!(set_session_cookie(answer), None, "{:?}", answer.headers);
}

#[then("el navegador recibe la orden de borrar la cookie de sesión")]
async fn browser_told_to_delete_cookie(world: &mut HttpWorld) {
    let header = session_cookie_header(last(world));
    let attributes: Vec<&str> = header.split(';').map(str::trim).collect();
    assert_eq!(attributes[0], "ceiba_session=", "{header:?}");
    assert!(attributes.contains(&"Max-Age=0"), "{header:?}");
    for kept in ["HttpOnly", "Secure", "SameSite=Strict", "Path=/"] {
        assert!(attributes.contains(&kept), "{kept:?} missing in {header:?}");
    }
}

#[when(expr = "el navegador {string} pregunta quién soy")]
async fn browser_asks_who_i_am(world: &mut HttpWorld, name: String) {
    let answer = send_from(world, &name, Call::new(Method::GET, "/me")).await;
    world.last = Some(answer);
}

#[when("un navegador sin sesión pregunta quién soy")]
async fn anonymous_asks_who_i_am(world: &mut HttpWorld) {
    let answer = send(&world.app, Call::new(Method::GET, "/me")).await;
    world.last = Some(answer);
}

#[when(expr = "un navegador con la cookie de sesión {string} pregunta quién soy")]
async fn made_up_cookie_asks_who_i_am(world: &mut HttpWorld, token: String) {
    let call = Call {
        cookie: Some(&token),
        ..Call::new(Method::GET, "/me")
    };
    let answer = send(&world.app, call).await;
    world.last = Some(answer);
}

#[then(expr = "la respuesta dice que soy {string}")]
async fn answer_says_i_am(world: &mut HttpWorld, username: String) {
    let account = account_named(world, &username).await;
    let body = last_json(world);
    assert_eq!(body["username"], json!(username));
    assert_eq!(body["email"], json!(default_email(&username)));
    assert_eq!(body["account_id"], json!(account.id().as_id().to_string()));
}

fn assert_identifier(text: &str) {
    assert!(text.parse::<Id>().is_ok(), "{text:?} is not an identifier");
}

/// The words of the scenarios for the state of a membership.
fn membership_state(expelled: bool) -> &'static str {
    if expelled { "expulsado" } else { "activa" }
}

#[then("la respuesta trae estas organizaciones:")]
async fn answer_has_organizations(world: &mut HttpWorld, step: &Step) {
    let table = step.table.as_ref().expect("a table of organizations");
    let expected: Vec<Vec<String>> = table.rows.iter().skip(1).cloned().collect();
    let organizations = last_json(world)["organizations"]
        .as_array()
        .expect("a list of organizations");
    let seen: Vec<Vec<String>> = organizations
        .iter()
        .map(|organization| {
            assert_identifier(organization["id"].as_str().unwrap());
            vec![
                organization["name"].as_str().unwrap().to_owned(),
                organization["role"].as_str().unwrap().to_owned(),
                membership_state(organization["expelled"].as_bool().unwrap()).to_owned(),
            ]
        })
        .collect();
    assert_eq!(seen, expected);
}

#[when(expr = "pasan {int} días")]
async fn days_pass(world: &mut HttpWorld, days: u64) {
    world
        .ports
        .clock
        .advance(Duration::from_secs(days * 24 * 60 * 60));
}

#[when(expr = "el navegador {string} consulta sus sesiones")]
async fn browser_lists_sessions(world: &mut HttpWorld, name: String) {
    let answer = send_from(world, &name, Call::new(Method::GET, "/sessions")).await;
    world.last = Some(answer);
}

fn session_status_text(status: &str) -> &'static str {
    match status {
        "active" => "activa",
        "revoked" => "revocada",
        "expired" => "vencida",
        other => panic!("unknown session status {other:?}"),
    }
}

#[then("la respuesta trae estas sesiones:")]
async fn answer_has_sessions(world: &mut HttpWorld, step: &Step) {
    let table = step.table.as_ref().expect("a table of sessions");
    let expected: Vec<Vec<String>> = table.rows.iter().skip(1).cloned().collect();
    let sessions = last_json(world)["sessions"]
        .as_array()
        .expect("a list of sessions");
    let seen: Vec<Vec<String>> = sessions
        .iter()
        .map(|session| {
            assert_identifier(session["id"].as_str().unwrap());
            instant(session["started_at"].as_str().unwrap());
            instant(session["expires_at"].as_str().unwrap());
            vec![
                session["device"].as_str().unwrap_or_default().to_owned(),
                session_status_text(session["status"].as_str().unwrap()).to_owned(),
                if session["current"].as_bool().unwrap() {
                    "sí"
                } else {
                    "no"
                }
                .to_owned(),
            ]
        })
        .collect();
    assert_eq!(seen, expected);
}

#[then("la respuesta no contiene ningún token de sesión")]
async fn answer_has_no_token(world: &mut HttpWorld) {
    let text = &last(world).text;
    for browser in world.browsers.values() {
        if let Some(token) = &browser.token {
            assert!(!text.contains(token.as_str()), "{text}");
        }
    }
}

#[when(expr = "el navegador {string} cierra su sesión")]
async fn browser_logs_out(world: &mut HttpWorld, name: String) {
    let answer = send_from(world, &name, Call::new(Method::DELETE, "/sessions/current")).await;
    world.last = Some(answer);
}

#[given(expr = "que el navegador {string} cerró su sesión")]
async fn browser_logged_out(world: &mut HttpWorld, name: String) {
    let answer = send_from(world, &name, Call::new(Method::DELETE, "/sessions/current")).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

#[when(expr = "el navegador {string} cierra la sesión del {string}")]
async fn browser_closes_session_of(world: &mut HttpWorld, name: String, other: String) {
    let session = session_of(world, &other);
    let call = Call::new(Method::DELETE, format!("/sessions/{session}"));
    let answer = send_from(world, &name, call).await;
    world.last = Some(answer);
}

#[when(expr = "el navegador {string} cierra su sesión dos veces a la vez")]
async fn browser_logs_out_twice_at_once(world: &mut HttpWorld, name: String) {
    let token = token_of(world, &name);
    let call = || Call {
        cookie: Some(&token),
        ..Call::new(Method::DELETE, "/sessions/current")
    };
    let (a, b) = tokio::join!(send(&world.app, call()), send(&world.app, call()));
    keep_cookies(browser(world, &name), &a);
    keep_cookies(browser(world, &name), &b);
    world.simultaneous = vec![a, b];
}

#[then(expr = "la cookie que tenía el navegador {string} ya no sirve")]
async fn old_cookie_no_longer_works(world: &mut HttpWorld, name: String) {
    let token = token_of(world, &name);
    assert!(!token_works(world, &token).await);
}

#[then(expr = "el navegador {string} sigue con su sesión")]
async fn browser_keeps_session(world: &mut HttpWorld, name: String) {
    let browser = world.browsers.get(&name).cloned().unwrap_or_default();
    let token = browser
        .cookie()
        .unwrap_or_else(|| panic!("the browser {name:?} has no session cookie"));
    assert!(token_works(world, token).await);
}

// ---------------------------------------------------------------------------
// Changing the password (E1-4)
// ---------------------------------------------------------------------------

#[given(
    expr = "que el navegador {string} falló {int} veces la contraseña actual al cambiar la contraseña"
)]
async fn failed_to_change_password(world: &mut HttpWorld, browser: String, times: usize) {
    for _ in 0..times {
        let answer =
            change_password_from(world, &browser, "Clave-Equivocada", "Otra-Clave-Nueva").await;
        assert_eq!(answer.status, 422, "{}", answer.text);
    }
}

#[when(expr = "el navegador {string} cambia la contraseña de {string} a {string}")]
async fn browser_changes_password(
    world: &mut HttpWorld,
    name: String,
    current: String,
    new: String,
) {
    let answer = change_password_from(world, &name, &current, &new).await;
    world.last = Some(answer);
}

#[given(expr = "que el navegador {string} cambió la contraseña de {string} a {string}")]
async fn browser_changed_password(
    world: &mut HttpWorld,
    name: String,
    current: String,
    new: String,
) {
    let answer = change_password_from(world, &name, &current, &new).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

async fn change_password_from(
    world: &mut HttpWorld,
    name: &str,
    current: &str,
    new: &str,
) -> Answer {
    let call = Call {
        body: Some(json!({ "current_password": current, "new_password": new })),
        ..Call::new(Method::PUT, "/account/password")
    };
    send_from(world, name, call).await
}

// ---------------------------------------------------------------------------
// Members and team code (E1-5, E1-2, E1-8)
// ---------------------------------------------------------------------------

#[when(expr = "el navegador {string} consulta los miembros de la organización")]
async fn browser_lists_members(world: &mut HttpWorld, name: String) {
    let path = format!("/organizations/{}/members", organization(world));
    let answer = send_from(world, &name, Call::new(Method::GET, path)).await;
    world.last = Some(answer);
}

#[when(expr = "el navegador {string} consulta los miembros de una organización que no existe")]
async fn browser_lists_members_of_nowhere(world: &mut HttpWorld, name: String) {
    let nowhere = Id::new_v7(world.ports.clock.now());
    let path = format!("/organizations/{nowhere}/members");
    let answer = send_from(world, &name, Call::new(Method::GET, path)).await;
    world.last = Some(answer);
}

/// The words of the scenarios for a role in the organization.
fn role_in_api(role: &str) -> &str {
    match role {
        "miembro" => "member",
        other => other,
    }
}

#[then("la respuesta trae estos miembros:")]
async fn answer_has_members(world: &mut HttpWorld, step: &Step) {
    let table = step.table.as_ref().expect("a table of members");
    // The members of a project (D30) have two columns, those of the
    // organization four.
    if table.rows[0].len() == 2 {
        answer_has_project_members(world, table).await;
        return;
    }
    let expected: Vec<Vec<String>> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| {
            vec![
                row[0].clone(),
                role_in_api(&row[1]).to_owned(),
                row[2].clone(),
                row[3].clone(),
            ]
        })
        .collect();
    let members = last_json(world)["members"]
        .as_array()
        .expect("a list of members");
    let seen: Vec<Vec<String>> = members
        .iter()
        .map(|member| {
            assert_identifier(member["account_id"].as_str().unwrap());
            let state = if !member["active"].as_bool().unwrap() {
                "desactivada"
            } else {
                membership_state(member["expelled"].as_bool().unwrap())
            };
            vec![
                member["username"].as_str().unwrap().to_owned(),
                member["role"].as_str().unwrap().to_owned(),
                state.to_owned(),
                member["email"].as_str().unwrap_or_default().to_owned(),
            ]
        })
        .collect();
    assert_eq!(seen, expected);
}

#[when(expr = "el navegador {string} consulta el código del equipo")]
async fn browser_views_team_code(world: &mut HttpWorld, name: String) {
    let path = format!("/organizations/{}/team-code", organization(world));
    let answer = send_from(world, &name, Call::new(Method::GET, path)).await;
    world.last = Some(answer);
}

#[when(expr = "el navegador {string} regenera el código del equipo")]
async fn browser_regenerates_team_code(world: &mut HttpWorld, name: String) {
    let path = format!("/organizations/{}/team-code", organization(world));
    let answer = send_from(world, &name, Call::new(Method::POST, path)).await;
    world.last = Some(answer);
}

#[then(expr = "la respuesta trae el código del equipo {string}")]
async fn answer_has_team_code(world: &mut HttpWorld, team_code: String) {
    assert_eq!(last_json(world)["team_code"], json!(team_code));
}

// ---------------------------------------------------------------------------
// Resetting a password (E1-6)
// ---------------------------------------------------------------------------

#[when(expr = "el navegador {string} genera un código para restablecer la contraseña de {string}")]
async fn browser_issues_reset_code(world: &mut HttpWorld, name: String, username: String) {
    let path = format!(
        "/organizations/{}/members/{username}/password-reset",
        organization(world)
    );
    let answer = send_from(world, &name, Call::new(Method::POST, path)).await;
    if answer.status == 201 {
        let code = answer.json.as_ref().and_then(|body| body["code"].as_str());
        world.reset_code = code.map(str::to_owned);
    }
    world.last = Some(answer);
}

#[then("la respuesta trae el código de un solo uso y cuándo vence")]
async fn answer_has_reset_code(world: &mut HttpWorld) {
    let body = last_json(world);
    let code = body["code"].as_str().expect("a code");
    assert!(!code.is_empty());
    let expires_at = instant(body["expires_at"].as_str().expect("an expiry"));
    assert!(expires_at > world.ports.clock.now());
}

async fn use_reset_code(world: &mut HttpWorld, code: &str, password: &str) {
    let call = Call {
        body: Some(json!({ "code": code, "new_password": password })),
        ..Call::new(Method::POST, "/password-resets")
    };
    let answer = send(&world.app, call).await;
    world.last = Some(answer);
}

#[when(expr = "un navegador sin sesión usa ese código para elegir la contraseña {string}")]
async fn anonymous_uses_that_code(world: &mut HttpWorld, password: String) {
    let code = world.reset_code.clone().expect("a code was issued");
    use_reset_code(world, &code, &password).await;
}

#[when(expr = "un navegador sin sesión usa el código {string} para elegir la contraseña {string}")]
async fn anonymous_uses_code(world: &mut HttpWorld, code: String, password: String) {
    use_reset_code(world, &code, &password).await;
}

// ---------------------------------------------------------------------------
// Expelling and readmitting (E1-7)
// ---------------------------------------------------------------------------

fn expulsion_path(world: &HttpWorld, username: &str) -> String {
    format!(
        "/organizations/{}/members/{username}/expulsion",
        organization(world)
    )
}

#[when(expr = "el navegador {string} expulsa a {string}")]
async fn browser_expels(world: &mut HttpWorld, name: String, username: String) {
    let call = Call::new(Method::POST, expulsion_path(world, &username));
    let answer = send_from(world, &name, call).await;
    world.last = Some(answer);
}

#[when(expr = "el navegador {string} readmite a {string}")]
async fn browser_readmits(world: &mut HttpWorld, name: String, username: String) {
    let call = Call::new(Method::DELETE, expulsion_path(world, &username));
    let answer = send_from(world, &name, call).await;
    world.last = Some(answer);
}

#[when(expr = "los navegadores {string} y {string} expulsan a la vez a {string}")]
async fn browsers_expel_at_once(
    world: &mut HttpWorld,
    first: String,
    second: String,
    username: String,
) {
    let path = expulsion_path(world, &username);
    let first_token = token_of(world, &first);
    let second_token = token_of(world, &second);
    let (a, b) = tokio::join!(
        send(
            &world.app,
            Call {
                cookie: Some(&first_token),
                ..Call::new(Method::POST, path.clone())
            }
        ),
        send(
            &world.app,
            Call {
                cookie: Some(&second_token),
                ..Call::new(Method::POST, path.clone())
            }
        ),
    );
    world.simultaneous = vec![a, b];
}

// ---------------------------------------------------------------------------
// Appointing and removing admins (E18-4)
// ---------------------------------------------------------------------------

fn role_path(world: &HttpWorld, username: &str) -> String {
    format!(
        "/organizations/{}/members/{username}/role",
        organization(world)
    )
}

#[when(expr = "el navegador {string} cambia el rol de {string} a {string}")]
async fn browser_changes_role(world: &mut HttpWorld, name: String, username: String, role: String) {
    let call =
        Call::new(Method::PUT, role_path(world, &username)).with_body(json!({ "role": role }));
    let answer = send_from(world, &name, call).await;
    world.last = Some(answer);
}

#[when(expr = "el navegador {string} envía un cambio de rol de {string} sin el rol")]
async fn browser_changes_role_without_role(world: &mut HttpWorld, name: String, username: String) {
    let call = Call::new(Method::PUT, role_path(world, &username)).with_body(json!({}));
    let answer = send_from(world, &name, call).await;
    world.last = Some(answer);
}

#[when(
    expr = "los navegadores {string} y {string} se quitan como admin a la vez, {string} y {string}"
)]
async fn browsers_remove_admins_at_once(
    world: &mut HttpWorld,
    first: String,
    second: String,
    removed_by_first: String,
    removed_by_second: String,
) {
    let first_path = role_path(world, &removed_by_first);
    let second_path = role_path(world, &removed_by_second);
    let first_token = token_of(world, &first);
    let second_token = token_of(world, &second);
    let body = json!({ "role": "member" });
    let (a, b) = tokio::join!(
        send(
            &world.app,
            Call {
                cookie: Some(&first_token),
                ..Call::new(Method::PUT, first_path).with_body(body.clone())
            }
        ),
        send(
            &world.app,
            Call {
                cookie: Some(&second_token),
                ..Call::new(Method::PUT, second_path).with_body(body.clone())
            }
        ),
    );
    world.simultaneous = vec![a, b];
}

/// Stores the account inactive directly, whoever it is and with no session
/// of its own; how a person does it is in `activation.rs` (E1-10).
#[given(expr = "que la cuenta de {string} está desactivada en el servidor")]
async fn account_is_deactivated(world: &mut HttpWorld, username: String) {
    let account = account_named(world, &username).await;
    let deactivated = Account::restore(
        account.id(),
        account.username().clone(),
        account.email().cloned(),
        account.password_hash().cloned(),
        account.credential_version(),
        false,
        account.created_at(),
        account.updated_at(),
    );
    let outcome = world.ports.accounts.save(&deactivated, &[]).await.unwrap();
    assert_eq!(outcome, AccountSaveOutcome::Saved);
}

// ---------------------------------------------------------------------------
// What the HTTP adapter adds
// ---------------------------------------------------------------------------

/// Reads a request line of the scenarios: `POST /api/v1/sessions`.
pub(crate) fn request_line(line: &str) -> (Method, String) {
    let (method, path) = line.split_once(' ').expect("a method and a path");
    let path = path
        .strip_prefix(API_PREFIX)
        .expect("a path of the API")
        .to_owned();
    (method.parse().unwrap(), path)
}

#[when(expr = "un navegador envía a {string} un cuerpo que no es JSON")]
async fn sends_body_that_is_not_json(world: &mut HttpWorld, line: String) {
    let (method, path) = request_line(&line);
    let call = Call {
        raw_body: Some("username=ana&password=Clave-de-Prueba".to_owned()),
        ..Call::new(method, path)
    };
    let answer = send(&world.app, call).await;
    world.last = Some(answer);
}

#[when(expr = "un navegador envía {string}")]
async fn sends(world: &mut HttpWorld, line: String) {
    let (method, path) = request_line(&line);
    let answer = send(&world.app, Call::new(method, path)).await;
    world.last = Some(answer);
}

#[when(expr = "una página de {string} usa el navegador {string} para cerrar su sesión")]
async fn other_site_logs_out(world: &mut HttpWorld, site: String, name: String) {
    let call = Call {
        origin: Some(&site),
        ..Call::new(Method::DELETE, "/sessions/current")
    };
    let answer = send_from(world, &name, call).await;
    world.last = Some(answer);
}

#[given(expr = "que el servidor permite el origen {string}")]
async fn server_allows_origin(world: &mut HttpWorld, origin: String) {
    let mut config = world.config.clone();
    config.allowed_origins.push(origin);
    world.reconfigure(config);
}

#[when(expr = "una página de {string} usa el navegador {string} para preguntar quién soy")]
async fn other_origin_asks_who_i_am(world: &mut HttpWorld, site: String, name: String) {
    let call = Call {
        origin: Some(&site),
        ..Call::new(Method::GET, "/me")
    };
    let answer = send_from(world, &name, call).await;
    world.last = Some(answer);
}

#[when(expr = "una página de {string} pregunta si puede enviar {string} con JSON a {string}")]
async fn preflight(world: &mut HttpWorld, site: String, method: String, path: String) {
    let request = Request::builder()
        .method(Method::OPTIONS)
        .uri(format!("{API_PREFIX}{path}"))
        .header(HOST, SERVER_HOST)
        .header(ORIGIN, &site)
        .header("access-control-request-method", &method)
        .header("access-control-request-headers", "content-type")
        .body(Body::empty())
        .unwrap();
    world.last = Some(answer_of(&world.app, request).await);
}

pub(crate) fn header_of<'a>(answer: &'a Answer, name: &str) -> Option<&'a str> {
    answer
        .headers
        .get(name)
        .and_then(|value| value.to_str().ok())
}

#[then(expr = "la respuesta deja leerla a {string} con credenciales")]
async fn readable_by(world: &mut HttpWorld, origin: String) {
    let answer = last(world);
    assert_eq!(
        header_of(answer, "access-control-allow-origin"),
        Some(origin.as_str())
    );
    assert_eq!(
        header_of(answer, "access-control-allow-credentials"),
        Some("true")
    );
    assert!(
        answer.headers.get_all("vary").iter().any(|value| value
            .to_str()
            .is_ok_and(|v| v.to_ascii_lowercase().contains("origin"))),
        "a cache must keep one answer per origin: {:?}",
        answer.headers
    );
}

#[then(expr = "la respuesta permite el método {string} y la cabecera {string}")]
async fn preflight_allows(world: &mut HttpWorld, method: String, header: String) {
    let answer = last(world);
    let methods = header_of(answer, "access-control-allow-methods").unwrap_or_default();
    assert!(
        methods.split(',').any(|m| m.trim() == method),
        "{methods:?}"
    );
    let headers = header_of(answer, "access-control-allow-headers").unwrap_or_default();
    assert!(
        headers
            .split(',')
            .any(|h| h.trim().eq_ignore_ascii_case(&header)),
        "{headers:?}"
    );
}

#[then(
    expr = "la página puede leer la cabecera {string}, que dice cuánto esperar cuando hay un límite"
)]
async fn header_exposed(world: &mut HttpWorld, name: String) {
    let exposed = header_of(last(world), "access-control-expose-headers").unwrap_or_default();
    assert!(
        exposed
            .split(',')
            .any(|h| h.trim().eq_ignore_ascii_case(&name)),
        "{exposed:?}"
    );
}

#[then("la respuesta no deja leerla a ningún otro origen")]
async fn not_readable_by_others(world: &mut HttpWorld) {
    let answer = last(world);
    assert_eq!(header_of(answer, "access-control-allow-origin"), None);
    assert_eq!(header_of(answer, "access-control-allow-credentials"), None);
}

#[given("que el almacenamiento del servidor falla")]
async fn storage_fails(world: &mut HttpWorld) {
    world.ports.accounts.start_failing();
}

#[given("que guardar las cuentas falla en el servidor")]
async fn account_saves_fail(world: &mut HttpWorld) {
    world.ports.accounts.start_failing_saves();
}

#[then("la respuesta no contiene el mensaje del fallo del almacenamiento")]
async fn answer_hides_storage_failure(world: &mut HttpWorld) {
    let answer = last(world);
    assert!(!answer.text.contains(STORAGE_FAILURE), "{}", answer.text);
    assert!(!answer.text.contains("secret-detail"), "{}", answer.text);
    for value in answer.headers.values() {
        let value = value.to_str().unwrap_or_default();
        assert!(!value.contains("secret-detail"), "{value}");
    }
    assert!(
        crate::logs::any_record_contains(world, STORAGE_FAILURE),
        "the failure was not logged"
    );
}

// ---------------------------------------------------------------------------
// Limits (E1-11)
// ---------------------------------------------------------------------------

fn address(text: &str) -> IpAddr {
    text.parse().unwrap()
}

fn from_address(call: Call<'static>, from: IpAddr) -> Call<'static> {
    Call {
        address: Some(from),
        ..call
    }
}

#[given(expr = "que pasan {int} segundos")]
async fn seconds_pass(world: &mut HttpWorld, seconds: u64) {
    world.ports.clock.advance(Duration::from_secs(seconds));
}

#[then(expr = "la respuesta pide reintentar en {int} segundos")]
async fn answer_asks_to_retry_in(world: &mut HttpWorld, seconds: u64) {
    let answer = last(world);
    let retry_after = answer
        .headers
        .get(axum::http::header::RETRY_AFTER)
        .unwrap_or_else(|| panic!("no Retry-After in {:?}", answer.headers));
    assert_eq!(retry_after.to_str().unwrap(), seconds.to_string());
}

#[given(expr = "que {string} falló {int} veces seguidas al iniciar sesión desde el navegador")]
async fn failed_to_log_in(world: &mut HttpWorld, username: String, times: usize) {
    for _ in 0..times {
        let answer = send(&world.app, log_in_call(&username, "Clave-Equivocada", None)).await;
        assert_eq!(answer.status, 401, "{}", answer.text);
    }
}

// --- Known devices ---

#[when(expr = "{string} inicia sesión desde el navegador {string} con la contraseña {string}")]
async fn logs_in_from_with(
    world: &mut HttpWorld,
    username: String,
    device: String,
    password: String,
) {
    let answer = log_in_from_with(world, &username, &device, &password).await;
    world.last = Some(answer);
}

#[then(
    expr = "el navegador {string} recibe la cookie de dispositivo con {string}, {string}, {string} y {string}"
)]
async fn browser_gets_device_cookie(
    world: &mut HttpWorld,
    name: String,
    first: String,
    second: String,
    third: String,
    fourth: String,
) {
    let answer = last(world);
    let header = device_cookie_header(answer)
        .unwrap_or_else(|| panic!("no device cookie in {:?}", answer.headers));
    let attributes = cookie_attributes(&header);
    for expected in [&first, &second, &third, &fourth] {
        assert!(
            attributes.contains(&expected.as_str()),
            "{expected:?} missing in {header:?}"
        );
    }
    let device = world
        .browsers
        .get(&name)
        .and_then(|browser| browser.device.clone())
        .unwrap_or_else(|| panic!("the browser {name:?} kept no device cookie"));
    assert!(!device.value.is_empty());
    assert_eq!(attributes[0], format!("ceiba_device={}", device.value));
    // Not the session's token under another name.
    assert_ne!(Some(device.value), set_session_cookie(answer));
}

#[then(expr = "la cookie de dispositivo dura {int} días")]
async fn device_cookie_lasts(world: &mut HttpWorld, days: u64) {
    let answer = last(world);
    let header = device_cookie_header(answer)
        .unwrap_or_else(|| panic!("no device cookie in {:?}", answer.headers));
    let max_age: u64 = cookie_attributes(&header)
        .iter()
        .find_map(|attribute| attribute.strip_prefix("Max-Age="))
        .expect("the device cookie has a Max-Age")
        .parse()
        .unwrap();
    assert_eq!(max_age, days * 24 * 60 * 60);
}

#[then("el cuerpo de la respuesta no contiene la marca del dispositivo")]
async fn body_hides_device_mark(world: &mut HttpWorld) {
    let answer = last(world);
    let header = device_cookie_header(answer)
        .unwrap_or_else(|| panic!("no device cookie in {:?}", answer.headers));
    let value = cookie_attributes(&header)[0].trim_start_matches("ceiba_device=");
    assert!(!value.is_empty());
    assert!(!answer.text.contains(value), "{}", answer.text);
}

#[then(expr = "el navegador {string} conserva la cookie de dispositivo")]
async fn browser_keeps_device_cookie(world: &mut HttpWorld, name: String) {
    let answer = last(world);
    assert_eq!(answer.status, 204, "{}", answer.text);
    assert_eq!(device_cookie_header(answer), None, "{:?}", answer.headers);
    let kept = world
        .browsers
        .get(&name)
        .is_some_and(|browser| browser.device.is_some());
    assert!(kept, "the browser {name:?} has no device cookie");
}

#[given(
    expr = "que la dirección {string} intentó iniciar sesión {int} veces con nombres distintos"
)]
async fn address_tried_to_log_in(world: &mut HttpWorld, from: String, times: usize) {
    let from = address(&from);
    for attempt in 0..times {
        let call = log_in_call(&format!("intruso-{attempt}"), PASSWORD, None);
        let answer = send(&world.app, from_address(call, from)).await;
        assert_eq!(answer.status, 401, "{}", answer.text);
    }
}

#[when(expr = "la dirección {string} intenta iniciar sesión como {string}")]
async fn address_logs_in_as(world: &mut HttpWorld, from: String, username: String) {
    let call = log_in_call(&username, PASSWORD, None);
    let answer = send(&world.app, from_address(call, address(&from))).await;
    world.last = Some(answer);
}

#[when(
    expr = "la dirección {string} intenta iniciar sesión como {string} con la contraseña {string}"
)]
async fn address_logs_in_with(
    world: &mut HttpWorld,
    from: String,
    username: String,
    password: String,
) {
    let call = log_in_call(&username, &password, None);
    let answer = send(&world.app, from_address(call, address(&from))).await;
    world.last = Some(answer);
}

#[when(expr = "la dirección {string} intenta fundar una organización")]
async fn address_founds(world: &mut HttpWorld, from: String) {
    let call = found_call("bruno", &default_email("bruno"), PASSWORD, "Otra");
    let answer = send(&world.app, from_address(call, address(&from))).await;
    world.last = Some(answer);
}

#[when(expr = "la dirección {string} intenta registrarse con el código del equipo")]
async fn address_registers(world: &mut HttpWorld, from: String) {
    let call = register_call("K7QM-2XRD-9TFA", "bruno");
    let answer = send(&world.app, from_address(call, address(&from))).await;
    world.last = Some(answer);
}

#[when(expr = "la dirección {string} intenta reactivar una cuenta")]
async fn address_reactivates(world: &mut HttpWorld, from: String) {
    let call = Call {
        path: "/sessions/reactivation".into(),
        ..log_in_call("bruno", PASSWORD, None)
    };
    let answer = send(&world.app, from_address(call, address(&from))).await;
    world.last = Some(answer);
}

#[when(expr = "la dirección {string} intenta usar un código para restablecer una contraseña")]
async fn address_uses_reset_code(world: &mut HttpWorld, from: String) {
    let call = Call {
        body: Some(json!({ "code": "codigo-inventado", "new_password": "Otra-Clave-Valida" })),
        ..Call::new(Method::POST, "/password-resets")
    };
    let answer = send(&world.app, from_address(call, address(&from))).await;
    world.last = Some(answer);
}

#[given(expr = "que {string} inició sesión desde el navegador {string} con la dirección {string}")]
async fn logged_in_from_address(
    world: &mut HttpWorld,
    username: String,
    device: String,
    from: String,
) {
    browser(world, &device).address = Some(address(&from));
    let answer = log_in_from(world, &username, &device).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[when(expr = "el navegador {string} pregunta quién soy {int} veces")]
async fn browser_asks_who_i_am_times(world: &mut HttpWorld, name: String, times: usize) {
    let mut answers = Vec::with_capacity(times);
    for _ in 0..times {
        answers.push(send_from(world, &name, Call::new(Method::GET, "/me")).await);
    }
    world.simultaneous = answers;
}

#[then(expr = "todas las respuestas son {int}")]
async fn all_answers_are(world: &mut HttpWorld, status: u16) {
    assert!(!world.simultaneous.is_empty());
    for answer in &world.simultaneous {
        assert_eq!(answer.status, status, "{}", answer.text);
    }
}

#[when(
    expr = "la dirección {string} intenta iniciar sesión {int} veces a la vez con nombres distintos"
)]
async fn address_logs_in_at_once(world: &mut HttpWorld, from: String, times: usize) {
    let from = address(&from);
    // Spawned, so they run on several threads of the runtime at once and
    // really race for the budget of the address.
    let mut requests = tokio::task::JoinSet::new();
    for attempt in 0..times {
        let app = world.app.clone();
        let call = from_address(
            log_in_call(&format!("intruso-{attempt}"), PASSWORD, None),
            from,
        );
        requests.spawn(async move { send(&app, call).await });
    }
    world.simultaneous = requests.join_all().await;
}

#[then(expr = "{int} de las respuestas son {int}")]
async fn some_answers_are(world: &mut HttpWorld, count: usize, status: u16) {
    let seen = world
        .simultaneous
        .iter()
        .filter(|answer| answer.status == status)
        .count();
    assert_eq!(seen, count, "{:?}", world.simultaneous);
}

#[then(expr = "{int} de las respuestas es {int} con el error {string}")]
async fn some_answers_are_error(world: &mut HttpWorld, count: usize, status: u16, code: String) {
    let seen = world
        .simultaneous
        .iter()
        .filter(|answer| answer.status == status && error_code(answer) == Some(code.as_str()))
        .count();
    assert_eq!(seen, count, "{:?}", world.simultaneous);
}

#[given(expr = "que el servidor comprueba como mucho {int} contraseñas a la vez")]
async fn server_checks_at_most(world: &mut HttpWorld, places: usize) {
    let config = ceiba_http::HttpConfig {
        max_password_checks: places,
        ..world.config.clone()
    };
    world.reconfigure(config);
}

/// Starts `count` logins whose password checks stay inside the hasher until
/// the scenario lets them go, and waits until they are all inside.
///
/// The hasher port is synchronous, so a held check blocks the thread it
/// runs on. Each request runs on a thread of the blocking pool, never on a
/// worker of the runtime, so the held checks cannot starve the steps and
/// requests that must run meanwhile.
#[given(expr = "que hay {int} comprobaciones de contraseña en curso")]
async fn checks_in_progress(world: &mut HttpWorld, count: usize) {
    world.ports.hasher.hold(count);
    let runtime = tokio::runtime::Handle::current();
    for _ in 0..count {
        let app = world.app.clone();
        let runtime = runtime.clone();
        world.in_flight.push(tokio::task::spawn_blocking(move || {
            runtime.block_on(send(&app, log_in_call("ana", PASSWORD, None)))
        }));
    }
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while world.ports.hasher.inside() < count {
        assert!(
            tokio::time::Instant::now() < deadline,
            "only {} of {count} checks started",
            world.ports.hasher.inside()
        );
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

#[given("que termina una de las comprobaciones en curso")]
async fn one_check_finishes(world: &mut HttpWorld) {
    world.ports.hasher.release_one();
    // Whichever of them was let go: wait until its answer is out, which
    // is after its place was freed.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(position) = world.in_flight.iter().position(|task| task.is_finished()) {
            let answer = world.in_flight.swap_remove(position).await.unwrap();
            assert_eq!(answer.status, 201, "{}", answer.text);
            return;
        }
        assert!(tokio::time::Instant::now() < deadline, "no check finished");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

#[when(expr = "un navegador envía a {string} un cuerpo de {int} bytes")]
async fn sends_body_of(world: &mut HttpWorld, line: String, size: usize) {
    let (method, path) = request_line(&line);
    // Valid JSON of exactly `size` bytes: only its size is wrong.
    let frame = r#"{"username":"ana","password":""}"#;
    let padding = "x".repeat(size - frame.len());
    let body = format!(r#"{{"username":"ana","password":"{padding}"}}"#);
    assert_eq!(body.len(), size);
    let call = Call {
        raw_body: Some(body),
        ..Call::new(method, path)
    };
    let answer = send(&world.app, call).await;
    world.last = Some(answer);
}

// ---------------------------------------------------------------------------
// Projects (E2-1, E2-2, E3-1, E3-2, E3-3; D30)
// ---------------------------------------------------------------------------

fn projects_path(world: &HttpWorld) -> String {
    format!("/organizations/{}/projects", organization(world))
}

/// The identifier the API gave the project with this key.
pub(crate) fn project_path(world: &HttpWorld, key: &str) -> String {
    let id = world
        .projects
        .get(key)
        .unwrap_or_else(|| panic!("no project {key:?} was created"));
    format!("{}/{id}", projects_path(world))
}

pub(crate) async fn account_id_text(world: &HttpWorld, username: &str) -> String {
    account_named(world, username)
        .await
        .id()
        .as_id()
        .to_string()
}

fn create_project_call(path: String, name: &str, key: &str, template: &str) -> Call<'static> {
    Call {
        body: Some(json!({ "name": name, "key": key, "template": template })),
        ..Call::new(Method::POST, path)
    }
}

/// Creates a project from the browser of `username` and remembers its
/// identifier when it was created.
pub(crate) async fn create_project(
    world: &mut HttpWorld,
    username: &str,
    name: &str,
    key: &str,
    template: &str,
) -> Answer {
    let call = create_project_call(projects_path(world), name, key, template);
    let answer = send_from(world, username, call).await;
    if answer.status == 201 {
        let id = answer.json.as_ref().unwrap()["project_id"]
            .as_str()
            .unwrap()
            .to_owned();
        world.projects.insert(key.to_owned(), id);
    }
    answer
}

async fn add_member(
    world: &mut HttpWorld,
    actor: &str,
    username: &str,
    key: &str,
    role: &str,
) -> Answer {
    let account_id = account_id_text(world, username).await;
    let call = Call {
        body: Some(json!({ "account_id": account_id, "role": role })),
        ..Call::new(
            Method::POST,
            format!("{}/members", project_path(world, key)),
        )
    };
    send_from(world, actor, call).await
}

#[given(expr = "que {string} y {string} se registraron en {string} con el código del equipo")]
async fn two_registered_with_team_code(
    world: &mut HttpWorld,
    first: String,
    second: String,
    _organization_name: String,
) {
    let organization_id = OrganizationId::new(organization(world).parse().unwrap());
    let team_code = world
        .ports
        .organizations
        .find_by_id(organization_id)
        .await
        .unwrap()
        .expect("the organization exists")
        .team_code()
        .to_string();
    for username in [first, second] {
        let answer = send(&world.app, register_call(&team_code, &username)).await;
        assert_eq!(answer.status, 201, "{}", answer.text);
    }
}

#[given(expr = "que {string}, {string} y {string} iniciaron sesión, cada uno en su navegador")]
async fn three_logged_in(world: &mut HttpWorld, first: String, second: String, third: String) {
    for username in [first, second, third] {
        let answer = log_in_from(world, &username, &username).await;
        assert_eq!(answer.status, 201, "{}", answer.text);
    }
}

#[given(expr = "que {string} expulsó a {string} de {string}")]
async fn expelled_from(
    world: &mut HttpWorld,
    actor: String,
    username: String,
    _organization_name: String,
) {
    let call = Call::new(Method::POST, expulsion_path(world, &username));
    let answer = send_from(world, &actor, call).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

#[when(expr = "{string} crea el proyecto {string} con la clave {string} y la plantilla {string}")]
async fn creates_project(
    world: &mut HttpWorld,
    username: String,
    name: String,
    key: String,
    template: String,
) {
    let answer = create_project(world, &username, &name, &key, &template).await;
    world.last = Some(answer);
}

#[when(
    expr = "{string} crea el proyecto {string} con la clave {string} y la plantilla {string} en el idioma {string}"
)]
async fn creates_project_in(
    world: &mut HttpWorld,
    username: String,
    name: String,
    key: String,
    template: String,
    language: String,
) {
    let call = Call {
        body: Some(json!({
            "name": name,
            "key": key,
            "template": template,
            "language": language,
        })),
        ..Call::new(Method::POST, projects_path(world))
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[then(expr = "el proyecto se creó en el idioma {string}")]
async fn created_in_language(world: &mut HttpWorld, tag: String) {
    let created: Vec<Language> = world
        .ports
        .project_events
        .published()
        .into_iter()
        .filter_map(|event| match event {
            ProjectEvent::ProjectCreated { language, .. } => Some(language),
            _ => None,
        })
        .collect();
    assert_eq!(created, [tag.parse::<Language>().unwrap()]);
}

#[given(expr = "que {string} creó el proyecto {string} con la clave {string}")]
async fn created_project(world: &mut HttpWorld, username: String, name: String, key: String) {
    let answer = create_project(world, &username, &name, &key, "scrum").await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[when(
    expr = "un navegador sin sesión crea el proyecto {string} con la clave {string} en {string}"
)]
async fn anonymous_creates_project(
    world: &mut HttpWorld,
    name: String,
    key: String,
    _organization_name: String,
) {
    let call = create_project_call(projects_path(world), &name, &key, "scrum");
    world.last = Some(send(&world.app, call).await);
}

#[when(expr = "{string} crea un proyecto en una organización que no existe")]
async fn creates_project_in_nowhere(world: &mut HttpWorld, username: String) {
    let nowhere = Id::new_v7(world.ports.clock.now());
    let path = format!("/organizations/{nowhere}/projects");
    let call = create_project_call(path, "Aplicación móvil", "APP", "scrum");
    world.last = Some(send_from(world, &username, call).await);
}

#[then(expr = "la respuesta trae el identificador del proyecto y la clave {string}")]
async fn answer_has_project_id_and_key(world: &mut HttpWorld, key: String) {
    let json = last_json(world);
    assert_identifier(json["project_id"].as_str().unwrap());
    assert_eq!(json["key"], key);
}

#[when(expr = "{string} consulta sus proyectos")]
async fn lists_projects(world: &mut HttpWorld, username: String) {
    let call = Call::new(Method::GET, projects_path(world));
    world.last = Some(send_from(world, &username, call).await);
}

#[then(expr = "{string} ve el proyecto {string} entre los suyos con el papel {string}")]
async fn sees_project_with_role(
    world: &mut HttpWorld,
    username: String,
    key: String,
    role: String,
) {
    let call = Call::new(Method::GET, projects_path(world));
    let answer = send_from(world, &username, call).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let projects = answer.json.as_ref().unwrap()["projects"]
        .as_array()
        .unwrap();
    let project = projects
        .iter()
        .find(|project| project["key"] == key)
        .unwrap_or_else(|| panic!("{username:?} does not see {key:?}: {}", answer.text));
    assert_eq!(project["role"], role);
}

#[then("la respuesta trae estos proyectos:")]
async fn answer_has_projects(world: &mut HttpWorld, step: &Step) {
    let table = step.table.as_ref().expect("a table of projects");
    let expected: Vec<Vec<String>> = table.rows.iter().skip(1).cloned().collect();
    let projects = last_json(world)["projects"]
        .as_array()
        .expect("a list of projects");
    let seen: Vec<Vec<String>> = projects
        .iter()
        .map(|project| {
            assert_identifier(project["project_id"].as_str().unwrap());
            ["key", "name", "role"]
                .map(|field| project[field].as_str().unwrap().to_owned())
                .to_vec()
        })
        .collect();
    assert_eq!(seen, expected);
}

async fn open_project(world: &mut HttpWorld, username: &str, key: &str) -> Answer {
    let call = Call::new(Method::GET, project_path(world, key));
    send_from(world, username, call).await
}

#[when(expr = "{string} abre el proyecto {string}")]
async fn opens_project(world: &mut HttpWorld, username: String, key: String) {
    let answer = open_project(world, &username, &key).await;
    world.last = Some(answer);
}

#[when(expr = "{string} abre un proyecto que no existe")]
async fn opens_missing_project(world: &mut HttpWorld, username: String) {
    let nowhere = Id::new_v7(world.ports.clock.now());
    let call = Call::new(Method::GET, format!("{}/{nowhere}", projects_path(world)));
    world.last = Some(send_from(world, &username, call).await);
}

#[then(
    expr = "{string} abre el proyecto {string} y el servidor responde {int} con el error {string}"
)]
async fn opens_project_and_is_refused(
    world: &mut HttpWorld,
    username: String,
    key: String,
    status: u16,
    code: String,
) {
    let answer = open_project(world, &username, &key).await;
    assert_problem(&answer, status, &code);
}

#[then(
    expr = "la respuesta trae el proyecto {string} con la clave {string}, la plantilla {string} y el papel {string}"
)]
async fn answer_has_project(
    world: &mut HttpWorld,
    name: String,
    key: String,
    template: String,
    role: String,
) {
    let json = last_json(world);
    assert_identifier(json["project_id"].as_str().unwrap());
    assert_eq!(json["name"], name);
    assert_eq!(json["key"], key);
    assert_eq!(json["template"], template);
    assert_eq!(json["role"], role);
}

#[when(expr = "{string} añade a {string} al proyecto {string} con el papel {string}")]
async fn adds_member(
    world: &mut HttpWorld,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    let answer = add_member(world, &actor, &username, &key, &role).await;
    world.last = Some(answer);
}

#[given(expr = "que {string} añadió a {string} al proyecto {string} con el papel {string}")]
async fn added_member(
    world: &mut HttpWorld,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    let answer = add_member(world, &actor, &username, &key, &role).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[when(expr = "{string} consulta los miembros del proyecto {string}")]
async fn lists_project_members(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(
        Method::GET,
        format!("{}/members", project_path(world, &key)),
    );
    world.last = Some(send_from(world, &username, call).await);
}

/// The members of a project, in no particular order (D30 does not fix one).
async fn answer_has_project_members(world: &mut HttpWorld, table: &cucumber::gherkin::Table) {
    let mut expected: Vec<Vec<String>> = table.rows.iter().skip(1).cloned().collect();
    let members = last_json(world)["members"]
        .as_array()
        .expect("a list of members")
        .clone();
    let mut seen = Vec::new();
    for member in &members {
        let account_id = member["account_id"].as_str().unwrap();
        let account = world
            .ports
            .accounts
            .inner
            .find_by_id(AccountId::new(account_id.parse().unwrap()))
            .await
            .unwrap()
            .expect("the member has an account");
        seen.push(vec![
            account.username().as_str().to_owned(),
            member["role"].as_str().unwrap().to_owned(),
        ]);
    }
    seen.sort();
    expected.sort();
    assert_eq!(seen, expected);
}

#[given(expr = "que {string} cambió el papel de {string} en el proyecto {string} a {string}")]
#[when(expr = "{string} cambia el papel de {string} en el proyecto {string} a {string}")]
async fn changes_member_role(
    world: &mut HttpWorld,
    actor: String,
    username: String,
    key: String,
    role: String,
) {
    let account_id = account_id_text(world, &username).await;
    let call = Call {
        body: Some(json!({ "role": role })),
        ..Call::new(
            Method::PUT,
            format!("{}/members/{account_id}", project_path(world, &key)),
        )
    };
    world.last = Some(send_from(world, &actor, call).await);
}

#[when(expr = "{string} quita a {string} del proyecto {string}")]
async fn removes_member(world: &mut HttpWorld, actor: String, username: String, key: String) {
    let account_id = account_id_text(world, &username).await;
    let call = Call::new(
        Method::DELETE,
        format!("{}/members/{account_id}", project_path(world, &key)),
    );
    world.last = Some(send_from(world, &actor, call).await);
}

#[given(expr = "que {string} quitó a {string} del proyecto {string}")]
async fn removed_member(world: &mut HttpWorld, actor: String, username: String, key: String) {
    let account_id = account_id_text(world, &username).await;
    let call = Call::new(
        Method::DELETE,
        format!("{}/members/{account_id}", project_path(world, &key)),
    );
    let answer = send_from(world, &actor, call).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

// ---------------------------------------------------------------------------
// The code of a project (E3-5)
// ---------------------------------------------------------------------------

#[given(expr = "que el próximo código de proyecto generado es {string}")]
async fn next_project_code(world: &mut HttpWorld, code: String) {
    world
        .ports
        .project_codes
        .queue(ProjectCode::parse(&code).unwrap());
}

#[when(expr = "{string} consulta el código del proyecto {string}")]
async fn views_project_code(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::GET, format!("{}/code", project_path(world, &key)));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} regenera el código del proyecto {string}")]
async fn regenerates_project_code(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::POST, format!("{}/code", project_path(world, &key)));
    world.last = Some(send_from(world, &username, call).await);
}

#[then(expr = "la respuesta trae el código del proyecto {string}")]
async fn answer_has_project_code(world: &mut HttpWorld, code: String) {
    assert_eq!(last_json(world)["code"], json!(code));
}

#[when(expr = "{string} entra con el código de proyecto {string}")]
async fn joins_with_project_code(world: &mut HttpWorld, username: String, code: String) {
    let call = Call {
        body: Some(json!({ "code": code })),
        ..Call::new(Method::POST, format!("{}/join", projects_path(world)))
    };
    world.last = Some(send_from(world, &username, call).await);
}

// ---------------------------------------------------------------------------
// Whether the server already has an organization (E1-1, D36)
// ---------------------------------------------------------------------------

#[when(expr = "alguien pregunta desde el navegador si el servidor ya tiene organización")]
async fn ask_server_status(world: &mut HttpWorld) {
    let answer = send(&world.app, Call::new(Method::GET, "/server")).await;
    world.last = Some(answer);
}

#[then(regex = r"^la respuesta dice que el servidor (no )?está fundado$")]
async fn server_status_says(world: &mut HttpWorld, not: String) {
    let answer = last(world);
    assert_eq!(
        answer.json,
        Some(json!({ "founded": not.is_empty(), "mode": "server" })),
        "{}",
        answer.text
    );
}

#[when(
    expr = "alguien pregunta {int} veces desde la misma dirección si el servidor ya tiene organización"
)]
async fn ask_server_status_many_times(world: &mut HttpWorld, times: usize) {
    world.simultaneous.clear();
    for _ in 0..times {
        let call = from_address(Call::new(Method::GET, "/server"), address("203.0.113.9"));
        let answer = send(&world.app, call).await;
        world.simultaneous.push(answer);
    }
}

// --- The workflow of a project (E5-1, D38) ---

fn workflow_path(world: &HttpWorld, key: &str) -> String {
    format!("{}/workflow", project_path(world, key))
}

/// The workflow of the project as it is stored now.
async fn stored_workflow(world: &HttpWorld, key: &str) -> ceiba_workflow::domain::Workflow {
    use ceiba_workflow::application::ports::WorkflowRepository;
    let id: Id = world.projects[key].parse().unwrap();
    world
        .ports
        .workflows
        .find(ceiba_workflow::domain::ProjectId::new(id))
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("the project {key:?} has no workflow"))
}

/// The identifier of the status with that exact name.
pub(crate) async fn status_id_of(world: &HttpWorld, key: &str, name: &str) -> String {
    stored_workflow(world, key)
        .await
        .statuses()
        .iter()
        .find(|status| status.name().as_str() == name)
        .unwrap_or_else(|| panic!("no status {name:?}"))
        .id()
        .as_id()
        .to_string()
}

/// Every quoted text of a list such as `"A", "B" y "C"`, in order.
fn quoted_list(list: &str) -> Vec<String> {
    list.split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, text)| text.to_owned())
        .collect()
}

/// The statuses of the last answer: name, group and whether it is the
/// default done status.
fn answered_statuses(world: &HttpWorld) -> Vec<(String, String, bool)> {
    let answer = world.last.as_ref().expect("no answer");
    let json = answer
        .json
        .as_ref()
        .unwrap_or_else(|| panic!("{}", answer.text));
    let default_done = json["default_done"].as_str().unwrap();
    json["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|status| {
            (
                status["name"].as_str().unwrap().to_owned(),
                status["category"].as_str().unwrap().to_owned(),
                status["status_id"].as_str().unwrap() == default_done,
            )
        })
        .collect()
}

#[given(expr = "que el flujo del proyecto {string} ya está preparado")]
async fn workflow_prepared(world: &mut HttpWorld, key: String) {
    prepare_workflow(world, &key).await;
}

/// Delivers the creation of the project to the reaction that prepares its
/// workflow, at once, as the delivery of the server does an instant later.
pub(crate) async fn prepare_workflow(world: &HttpWorld, key: &str) {
    use ceiba_integration::ProjectTemplateReaction;
    use ceiba_kernel::{EventHandler, SystemClock, UuidV7Generator};
    let id: Id = world.projects[key].parse().unwrap();
    let created = world
        .ports
        .project_events
        .published()
        .into_iter()
        .find(|event| {
            matches!(event, ProjectEvent::ProjectCreated { .. }) && event.project_id().as_id() == id
        })
        .expect("the project was created");
    // What the delivery of the server does with `ProjectCreated` (D37).
    let reaction = ProjectTemplateReaction::new(
        world.ports.workflows.clone(),
        crate::support::RecordingWorkflowEvents::default(),
        SystemClock,
        UuidV7Generator::new(SystemClock),
    );
    reaction.handle(&created).await.unwrap();
}

#[when(expr = "{string} consulta el flujo del proyecto {string}")]
async fn views_workflow(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::GET, workflow_path(world, &key));
    world.last = Some(send_from(world, &username, call).await);
}

async fn add_status(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    name: &str,
    category: &str,
) -> Answer {
    let call = Call {
        body: Some(json!({ "name": name, "category": category })),
        ..Call::new(
            Method::POST,
            format!("{}/statuses", workflow_path(world, key)),
        )
    };
    send_from(world, username, call).await
}

#[given(
    expr = "que {string} añadió al flujo del proyecto {string} el estado {string} en el grupo {string}"
)]
async fn added_status(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    category: String,
) {
    let answer = add_status(world, &username, &key, &name, &category).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[when(
    expr = "{string} añade al flujo del proyecto {string} el estado {string} en el grupo {string}"
)]
async fn adds_status(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    category: String,
) {
    world.last = Some(add_status(world, &username, &key, &name, &category).await);
}

async fn put_status(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    status: &str,
    what: &str,
    body: Value,
) {
    let path = format!("{}/statuses/{status}/{what}", workflow_path(world, key));
    let call = Call {
        body: Some(body),
        ..Call::new(Method::PUT, path)
    };
    world.last = Some(send_from(world, username, call).await);
}

#[when(expr = "{string} renombra el estado {string} del proyecto {string} a {string}")]
async fn renames_status(
    world: &mut HttpWorld,
    username: String,
    from: String,
    key: String,
    to: String,
) {
    let status = status_id_of(world, &key, &from).await;
    put_status(
        world,
        &username,
        &key,
        &status,
        "name",
        json!({ "name": to }),
    )
    .await;
}

#[when(expr = "{string} renombra un estado que no existe del proyecto {string} a {string}")]
async fn renames_missing_status(world: &mut HttpWorld, username: String, key: String, to: String) {
    let status = Id::new_v7(Timestamp::UNIX_EPOCH).to_string();
    put_status(
        world,
        &username,
        &key,
        &status,
        "name",
        json!({ "name": to }),
    )
    .await;
}

#[when(expr = "{string} pasa el estado {string} del proyecto {string} al grupo {string}")]
async fn regroups_status(
    world: &mut HttpWorld,
    username: String,
    name: String,
    key: String,
    category: String,
) {
    let status = status_id_of(world, &key, &name).await;
    let body = json!({ "category": category });
    put_status(world, &username, &key, &status, "category", body).await;
}

#[when(regex = r#"^"([^"]+)" ordena los estados del proyecto "([^"]+)" así: (.+)$"#)]
async fn reorders_statuses(world: &mut HttpWorld, username: String, key: String, list: String) {
    let mut order = Vec::new();
    for name in quoted_list(&list) {
        order.push(status_id_of(world, &key, &name).await);
    }
    let call = Call {
        body: Some(json!({ "statuses": order })),
        ..Call::new(Method::PUT, format!("{}/order", workflow_path(world, &key)))
    };
    world.last = Some(send_from(world, &username, call).await);
}

// The mode of the board (E5-3, D100).

#[when(regex = r#"^"([^"]+)" elige en el proyecto "([^"]+)" el tablero con el cuerpo (.+)$"#)]
async fn chooses_board_mode(world: &mut HttpWorld, username: String, key: String, body: String) {
    let call = Call {
        body: Some(serde_json::from_str(&body).unwrap()),
        ..Call::new(Method::PUT, format!("{}/mode", workflow_path(world, &key)))
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[given(regex = r#"^que "([^"]+)" eligió en el proyecto "([^"]+)" el tablero con el cuerpo (.+)$"#)]
async fn chose_board_mode(world: &mut HttpWorld, username: String, key: String, body: String) {
    chooses_board_mode(world, username, key, body).await;
    let answer = world.last.as_ref().expect("an answer");
    assert_eq!(answer.status, 200, "{}", answer.text);
}

#[given(regex = r#"^que "([^"]+)" configuró así las columnas del proyecto "([^"]+)":$"#)]
#[when(regex = r#"^"([^"]+)" configura así las columnas del proyecto "([^"]+)":$"#)]
async fn configures_columns(world: &mut HttpWorld, username: String, key: String, step: &Step) {
    let from = columns_read_by(world, &username, &key).await;
    send_columns(world, &username, &key, from, step).await;
}

#[when(
    regex = r#"^"([^"]+)" configura las columnas del proyecto "([^"]+)" a partir de las que leyó antes:$"#
)]
async fn configures_stale_columns(
    world: &mut HttpWorld,
    username: String,
    key: String,
    step: &Step,
) {
    // One column per status, as before anyone joined them.
    let read = columns_read_by(world, &username, &key).await;
    let from = read
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|column| column["statuses"].as_array().unwrap())
        .map(|status| json!({ "statuses": [status] }))
        .collect();
    send_columns(world, &username, &key, from, step).await;
}

#[when(
    regex = r#"^"([^"]+)" configura así las columnas del proyecto "([^"]+)" creyendo que la columna "([^"]+)" tiene el límite (\d+):$"#
)]
async fn configures_from_another_limit(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    believed: u32,
    step: &Step,
) {
    let mut from = columns_read_by(world, &username, &key).await;
    for column in from.as_array_mut().unwrap() {
        if column["name"] == name.as_str() {
            column["wip_limit"] = json!(believed);
        }
    }
    send_columns(world, &username, &key, from, step).await;
}

#[then(expr = "la respuesta trae estas columnas y límites:")]
async fn answer_has_limits(world: &mut HttpWorld, step: &Step) {
    let json = world.last.as_ref().unwrap().json.clone().unwrap();
    let expected: Vec<(String, Value)> = step
        .table
        .as_ref()
        .expect("a table")
        .rows
        .iter()
        .skip(1)
        .map(|row| {
            let limit = (!row[1].is_empty()).then(|| row[1].parse::<u32>().unwrap());
            (row[0].clone(), json!(limit))
        })
        .collect();
    let columns: Vec<(String, Value)> = json["board"]["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| {
            // Always there, null without a limit.
            let limit = column.get("wip_limit").expect("a wip_limit").clone();
            (column["name"].as_str().unwrap().to_owned(), limit)
        })
        .collect();
    assert_eq!(columns, expected);
}

/// The columns as the API gives them.
async fn columns_read_by(world: &mut HttpWorld, username: &str, key: &str) -> Value {
    let call = Call::new(Method::GET, workflow_path(world, key));
    let answer = send_from(world, username, call).await;
    answer.json.unwrap()["board"]["columns"].clone()
}

async fn send_columns(world: &mut HttpWorld, username: &str, key: &str, from: Value, step: &Step) {
    let mut columns = Vec::new();
    for row in step.table.as_ref().expect("a table").rows.iter().skip(1) {
        let mut statuses = Vec::new();
        for name in row[1]
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            statuses.push(status_id_of(world, key, name).await);
        }
        let name = (!row[0].is_empty()).then(|| row[0].clone());
        let mut column = json!({ "name": name, "statuses": statuses });
        // A third column, if any, is the limit; empty, it is not sent.
        if let Some(limit) = row.get(2).filter(|cell| !cell.is_empty()) {
            column["wip_limit"] = serde_json::from_str(limit).expect("a limit is a number");
        }
        columns.push(column);
    }
    let call = Call {
        body: Some(json!({ "from": from, "columns": columns })),
        ..Call::new(
            Method::PUT,
            format!("{}/columns", workflow_path(world, key)),
        )
    };
    world.last = Some(send_from(world, username, call).await);
}

#[when(expr = "{string} quita el estado {string} del proyecto {string}")]
async fn removes_status(world: &mut HttpWorld, username: String, name: String, key: String) {
    let status = status_id_of(world, &key, &name).await;
    let path = format!("{}/statuses/{status}", workflow_path(world, &key));
    world.last = Some(send_from(world, &username, Call::new(Method::DELETE, path)).await);
}

#[when(expr = "{string} marca el estado {string} del proyecto {string} como hecho por defecto")]
async fn marks_default_done(world: &mut HttpWorld, username: String, name: String, key: String) {
    let status = status_id_of(world, &key, &name).await;
    let call = Call {
        body: Some(json!({ "status_id": status })),
        ..Call::new(
            Method::PUT,
            format!("{}/default-done", workflow_path(world, &key)),
        )
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[then(expr = "la respuesta trae estos estados:")]
async fn answer_has_statuses(world: &mut HttpWorld, step: &Step) {
    let table = step.table.as_ref().expect("a table");
    let expected: Vec<(String, String, bool)> = table
        .rows
        .iter()
        .skip(1)
        .map(|row| (row[0].clone(), row[1].clone(), row[2] == "sí"))
        .collect();
    assert_eq!(answered_statuses(world), expected);
}

#[then(regex = r"^la respuesta trae los estados (.+)$")]
async fn answer_has_names(world: &mut HttpWorld, list: String) {
    let names: Vec<String> = answered_statuses(world)
        .into_iter()
        .map(|(name, _, _)| name)
        .collect();
    assert_eq!(names, quoted_list(&list));
}

#[then(regex = r#"^la respuesta trae un tablero "([^"]+)" con las columnas (.+)$"#)]
async fn answer_has_board(world: &mut HttpWorld, mode: String, list: String) {
    let json = world.last.as_ref().unwrap().json.clone().unwrap();
    assert_eq!(json["board"]["mode"], mode.as_str());
    let columns: Vec<String> = json["board"]["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| column["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(columns, quoted_list(&list));
}

#[then(expr = "en la respuesta el estado {string} está en el grupo {string}")]
async fn answer_status_group(world: &mut HttpWorld, name: String, category: String) {
    let found = answered_statuses(world)
        .into_iter()
        .find(|(status, _, _)| *status == name)
        .unwrap_or_else(|| panic!("no status {name:?}"));
    assert_eq!(found.1, category);
}

#[then(expr = "en la respuesta el estado hecho por defecto es {string}")]
async fn answer_default_done(world: &mut HttpWorld, name: String) {
    let done: Vec<String> = answered_statuses(world)
        .into_iter()
        .filter(|(_, _, default)| *default)
        .map(|(status, _, _)| status)
        .collect();
    assert_eq!(done, [name]);
}

// Removing a status with issues (E4-1, D42)

/// The project and the status, as the issues module refers to them.
async fn issues_place(
    world: &HttpWorld,
    key: &str,
    name: &str,
) -> (
    ceiba_issues::domain::ProjectId,
    ceiba_issues::domain::StatusId,
) {
    let project: Id = world.projects[key].parse().unwrap();
    let status: Id = status_id_of(world, key, name).await.parse().unwrap();
    (
        ceiba_issues::domain::ProjectId::new(project),
        ceiba_issues::domain::StatusId::new(status),
    )
}

#[given(expr = "que hay una tarea en el estado {string} del proyecto {string}")]
async fn issue_in_status(world: &mut HttpWorld, name: String, key: String) {
    use ceiba_issues::application::ports::{CreateOutcome, IssueRepository};
    use ceiba_issues::domain::{
        AccountId, Creation, Issue, IssueId, IssueType, NewIssue, OrganizationId, ProjectKey,
        Status,
    };
    // The API of issues comes with part 3 of E4-1: the issue is stored
    // directly, in the status, as its use case would store it.
    let (project, status) = issues_place(world, &key, &name).await;
    let now = world.ports.clock.now();
    let draft = Issue::create(
        NewIssue {
            id: IssueId::new(Id::new_v7(now)),
            project_id: project,
            organization_id: OrganizationId::new(Id::new_v7(now)),
            project_key: &ProjectKey::new(&key),
            issue_type: IssueType::Task,
            title: "Publicar la aplicación",
            description: None,
            parent: None,
            status: &Status { id: status, name },
        },
        Creation {
            event_id: Id::new_v7(now),
            actor: AccountId::new(Id::new_v7(now)),
            now,
        },
    )
    .unwrap();
    let outcome = world.ports.issues.create(draft, &[]).await.unwrap();
    assert!(matches!(outcome, CreateOutcome::Created(_)));
}

#[given(expr = "que el estado {string} del proyecto {string} se quedó retirándose")]
async fn left_retiring(world: &mut HttpWorld, name: String, key: String) {
    use ceiba_workflow::application::ports::{SaveOutcome, WorkflowRepository};
    use ceiba_workflow::domain::{AccountId, Change, StatusId};
    // The first step of a removal whose process stopped right after (D42).
    let mut workflow = stored_workflow(world, &key).await;
    let status = StatusId::new(status_id_of(world, &key, &name).await.parse().unwrap());
    let now = world.ports.clock.now();
    let change = Change {
        event_id: Id::new_v7(now),
        actor: AccountId::new(Id::new_v7(now)),
        now,
    };
    let event = workflow.begin_removal(status, change).unwrap();
    let saved = world
        .ports
        .workflows
        .save(&workflow, &[event])
        .await
        .unwrap();
    assert_eq!(saved, SaveOutcome::Saved);
}

#[then(
    regex = r#"^en el flujo del proyecto "([^"]+)" el estado "([^"]*)" tiene "retiring" a (true|false)$"#
)]
async fn retiring_flag(world: &mut HttpWorld, key: String, name: String, retiring: String) {
    let retiring = retiring == "true";
    let stored = stored_workflow(world, &key).await;
    let status = stored
        .statuses()
        .iter()
        .find(|status| status.name().as_str() == name)
        .unwrap_or_else(|| panic!("no status {name:?}"));
    assert_eq!(status.is_retiring(), retiring);
    // A successful answer carries the workflow and says the same; a refused
    // removal (409) carries only the error, so the store alone is checked.
    if last(world).status == 200 {
        let statuses = last_json(world)["statuses"]
            .as_array()
            .expect("the answer carries the statuses");
        let shown = statuses
            .iter()
            .find(|shown| shown["name"] == json!(name))
            .unwrap_or_else(|| panic!("{name:?} is not in the answer"));
        assert_eq!(shown["retiring"], json!(retiring));
    }
}

#[then(expr = "el flujo del proyecto {string} ya no tiene el estado {string}")]
async fn no_longer_has_status(world: &mut HttpWorld, key: String, name: String) {
    let workflow = stored_workflow(world, &key).await;
    assert!(
        workflow
            .statuses()
            .iter()
            .all(|status| status.name().as_str() != name),
        "{name:?} is still in the workflow"
    );
}

#[then(expr = "el flujo del proyecto {string} sigue teniendo el estado {string}")]
async fn still_has_status(world: &mut HttpWorld, key: String, name: String) {
    let workflow = stored_workflow(world, &key).await;
    assert!(
        workflow
            .statuses()
            .iter()
            .any(|status| status.name().as_str() == name),
        "{name:?} is no longer in the workflow"
    );
}

#[then(expr = "issues tiene retirado el estado quitado del proyecto {string}")]
async fn removed_status_retired(world: &mut HttpWorld, key: String) {
    use ceiba_issues::application::ports::IssueRepository;
    let project: Id = world.projects[&key].parse().unwrap();
    let removed = world
        .ports
        .workflows
        .stored_events()
        .into_iter()
        .find_map(|event| match event {
            ceiba_workflow::domain::WorkflowEvent::StatusRemoved { status_id, .. } => {
                Some(status_id)
            }
            _ => None,
        })
        .expect("no StatusRemoved");
    let mark = world
        .ports
        .issues
        .find_retirement(
            ceiba_issues::domain::ProjectId::new(project),
            ceiba_issues::domain::StatusId::new(removed.as_id()),
        )
        .await
        .unwrap()
        .expect("no decision about the removed status");
    assert!(!mark.admits_issues(), "{mark:?}");
}

// The issues of a project (E4-1, D43)

pub(crate) fn issues_path(world: &HttpWorld, key: &str) -> String {
    format!("{}/issues", project_path(world, key))
}

/// Sends a JSON body with the given method from a named browser, and keeps
/// the answer: the steps of other modules use it (E4-4).
pub(crate) async fn send_json(
    world: &mut HttpWorld,
    username: &str,
    method: Method,
    path: String,
    body: Value,
) -> Answer {
    let call = Call {
        body: Some(body),
        ..Call::new(method, path)
    };
    send_from(world, username, call).await
}

/// Sends a body that is not JSON from a named browser (E4-6).
pub(crate) async fn send_raw(
    world: &mut HttpWorld,
    username: &str,
    path: String,
    body: String,
) -> Answer {
    let call = Call {
        raw_body: Some(body),
        ..Call::new(Method::POST, path)
    };
    send_from(world, username, call).await
}

/// Sends a request without a body from a named browser (E4-4).
pub(crate) async fn send_without_body(
    world: &mut HttpWorld,
    username: &str,
    method: Method,
    path: String,
) -> Answer {
    send_from(world, username, Call::new(method, path)).await
}

/// The identifier of the issue with that key, from the answers seen.
pub(crate) fn issue_id_of(world: &HttpWorld, key: &str) -> String {
    world
        .issue_ids
        .get(key)
        .unwrap_or_else(|| panic!("no issue {key:?} was created"))
        .clone()
}

/// Creates an issue with that body, keeping the identifier of what it
/// creates.
pub(crate) async fn create_issue(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    body: Value,
) -> Answer {
    let call = Call {
        body: Some(body),
        ..Call::new(Method::POST, issues_path(world, key))
    };
    let answer = send_from(world, username, call).await;
    if answer.status == 201
        && let Some(json) = &answer.json
        && let (Some(key), Some(id)) = (json["key"].as_str(), json["issue_id"].as_str())
    {
        world.issue_ids.insert(key.to_owned(), id.to_owned());
    }
    answer
}

#[given(
    expr = "que {string} creó en el proyecto {string} una tarea de tipo {string} con el título {string}"
)]
async fn created_issue(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_type: String,
    title: String,
) {
    let body = json!({ "type": issue_type, "title": title });
    let answer = create_issue(world, &username, &key, body).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[when(
    expr = "{string} crea en el proyecto {string} una tarea de tipo {string} con el título {string}"
)]
async fn creates_issue(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_type: String,
    title: String,
) {
    let body = json!({ "type": issue_type, "title": title });
    world.last = Some(create_issue(world, &username, &key, body).await);
}

#[when(
    expr = "{string} crea en el proyecto {string} una subtarea de {string} con el título {string} y la descripción {string}"
)]
async fn creates_subtask(
    world: &mut HttpWorld,
    username: String,
    key: String,
    parent: String,
    title: String,
    description: String,
) {
    let body = json!({
        "type": "subtask",
        "title": title,
        "description": description,
        "parent_id": issue_id_of(world, &parent),
    });
    world.last = Some(create_issue(world, &username, &key, body).await);
}

#[when(
    expr = "{string} crea en el proyecto {string} una tarea de tipo {string} con padre {string}"
)]
async fn creates_with_parent(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_type: String,
    parent: String,
) {
    let body = json!({
        "type": issue_type,
        "title": "Algo",
        "parent_id": issue_id_of(world, &parent),
    });
    world.last = Some(create_issue(world, &username, &key, body).await);
}

#[when(regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" una tarea con el cuerpo (.+)$"#)]
async fn creates_with_body(world: &mut HttpWorld, username: String, key: String, body: String) {
    let other = Id::new_v7(world.ports.clock.now()).to_string();
    let body = body
        .replace("<256 letras>", &"a".repeat(256))
        .replace("<otro uuid>", &other);
    let body: Value = serde_json::from_str(&body).unwrap();
    world.last = Some(create_issue(world, &username, &key, body).await);
}

#[given(
    expr = "que el estado {string} del proyecto {string} se retiró justo después de que {string} leyera el flujo"
)]
async fn retired_meanwhile(world: &mut HttpWorld, name: String, key: String, _username: String) {
    use ceiba_issues::application::ports::IssueRepository;
    use ceiba_issues::domain::{RetireAnswer, RetirementMark};
    // The workflow still offers the status, as the read did; issues already
    // retired it for a mark of a removal under way (D42).
    let (project, status) = issues_place(world, &key, &name).await;
    let answer = world
        .ports
        .issues
        .retire(project, status, RetirementMark::new(99))
        .await
        .unwrap();
    assert_eq!(answer, RetireAnswer::Retired);
}

#[when(expr = "{string} consulta las tareas del proyecto {string}")]
async fn lists_issues(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::GET, issues_path(world, &key));
    world.last = Some(send_from(world, &username, call).await);
}

#[then(expr = "la respuesta trae la tarea {string} de tipo {string} con el título {string}")]
async fn answer_has_issue(world: &mut HttpWorld, key: String, issue_type: String, title: String) {
    let json = last_json(world);
    assert_eq!(json["key"], json!(key));
    assert_eq!(json["type"], json!(issue_type));
    assert_eq!(json["title"], json!(title));
    assert_eq!(json["revision"], json!(1));
    assert!(json["number"].is_u64(), "{json}");
    assert!(json["reporter_id"].is_string(), "{json}");
    assert!(json["created_at"].is_string(), "{json}");
    assert_eq!(json["created_at"], json["updated_at"]);
}

#[then(expr = "la tarea de la respuesta está en el estado {string} del proyecto {string}")]
async fn answer_issue_status(world: &mut HttpWorld, name: String, key: String) {
    let status = status_id_of(world, &key, &name).await;
    assert_eq!(last_json(world)["status_id"], json!(status));
}

#[then("la tarea de la respuesta no tiene descripción ni padre")]
async fn answer_issue_alone(world: &mut HttpWorld) {
    let json = last_json(world);
    assert_eq!(json["description"], Value::Null);
    assert_eq!(json["parent_id"], Value::Null);
}

#[then(expr = "la tarea de la respuesta tiene como padre {string} y la descripción {string}")]
async fn answer_issue_parent(world: &mut HttpWorld, parent: String, description: String) {
    let parent = issue_id_of(world, &parent);
    let json = last_json(world);
    assert_eq!(json["parent_id"], json!(parent));
    assert_eq!(json["description"], json!(description));
}

#[then(expr = "la respuesta trae las tareas {string} y {string}")]
async fn answer_has_issues(world: &mut HttpWorld, one: String, other: String) {
    let keys: Vec<&str> = last_json(world)["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .map(|issue| issue["key"].as_str().expect("a key"))
        .collect();
    assert_eq!(keys, [one.as_str(), other.as_str()]);
}

#[given(
    expr = "que en el estado {string} del proyecto {string} las tareas {string} y {string} no dejan hueco entre ellas"
)]
async fn issues_without_a_gap(
    world: &mut HttpWorld,
    name: String,
    key: String,
    lower_key: String,
    upper_key: String,
) {
    use ceiba_issues::domain::{
        AccountId, Issue, IssueId, IssueNumber, IssueTitle, IssueType, Labels, OrganizationId,
    };
    // No rank fits between these two (D54); no sequence of moves through
    // the API reaches that quickly, so they are stored directly.
    let (project, status) = issues_place(world, &key, &name).await;
    let now = world.ports.clock.now();
    let lower = Rank::parse(&"a".repeat(Rank::MAX_LEN)).unwrap();
    let upper = Rank::parse(&format!("{}b", "a".repeat(Rank::MAX_LEN - 1))).unwrap();
    for (issue_key, rank) in [(lower_key, lower), (upper_key, upper)] {
        let number: u32 = issue_key
            .rsplit('-')
            .next()
            .and_then(|number| number.parse().ok())
            .unwrap_or_else(|| panic!("{issue_key:?} has no number"));
        let id = IssueId::new(Id::new_v7(now));
        let issue = Issue::restore(
            id,
            project,
            OrganizationId::new(Id::new_v7(now)),
            IssueNumber::new(number).unwrap(),
            IssueType::Task,
            IssueTitle::new("Tarea sin hueco").unwrap(),
            None,
            status,
            None,
            None,
            None,
            None,
            Labels::default(),
            None,
            None,
            None,
            AccountId::new(Id::new_v7(now)),
            now,
            now,
            1,
            rank,
        );
        world.ports.issues.seed_issue(issue).unwrap();
        world.issue_ids.insert(issue_key, id.as_id().to_string());
    }
}

#[then(expr = "la tarea {string} conserva el rango que tenía")]
async fn answer_keeps_rank(world: &mut HttpWorld, key: String) {
    let before = world
        .ranks
        .get(&key)
        .unwrap_or_else(|| panic!("the rank of {key:?} was not seen before"))
        .clone();
    assert_eq!(last_json(world)["rank"].as_str(), Some(before.as_str()));
}

#[given(expr = "que se anota el rango de la tarea {string}")]
async fn notes_rank(world: &mut HttpWorld, key: String) {
    use ceiba_issues::application::ports::IssueRepository;
    use ceiba_issues::domain::IssueId;
    let id = IssueId::new(issue_id_of(world, &key).parse().unwrap());
    let issue = world.ports.issues.find(id).await.unwrap().unwrap();
    world.ranks.insert(key, issue.rank().as_str().to_owned());
}

fn assert_issue_rank(issue: &Value, field: &str) {
    let rank = issue[field].as_str().expect("a rank string");
    assert!(!rank.is_empty(), "a non-empty rank");
    assert!(Rank::parse(rank).is_ok(), "a valid rank");
}

#[then(expr = "la tarea de la respuesta incluye el campo {string}")]
async fn answer_issue_has_rank(world: &mut HttpWorld, field: String) {
    let answer = last_json(world);
    assert!(answer.is_object(), "an issue object");
    assert_issue_rank(answer, &field);
}

#[then(expr = "las tareas de la respuesta incluyen el campo {string}")]
async fn answer_issues_have_rank(world: &mut HttpWorld, field: String) {
    let issues = last_json(world)["issues"]
        .as_array()
        .expect("a list of issues");
    for issue in issues {
        assert!(issue.is_object(), "an issue object");
        assert_issue_rank(issue, &field);
    }
}

// Editing issues (E4-2)

/// The body of an edit, with the identifiers the scenario knows put in
/// place of `<APP-1>`, `<luis>` and the like.
async fn edit_body(world: &mut HttpWorld, body: &str) -> String {
    let mut body = body.to_owned();
    let ids: Vec<(String, String)> = world
        .issue_ids
        .iter()
        .map(|(key, id)| (format!("<{key}>"), id.clone()))
        .collect();
    for (placeholder, id) in ids {
        body = body.replace(&placeholder, &id);
    }
    // Only the people the body names: a scenario may not have all three.
    for username in ["ana", "luis", "sara"] {
        let placeholder = format!("<{username}>");
        if body.contains(&placeholder) {
            let id = account_id_text(world, username).await;
            body = body.replace(&placeholder, &id);
        }
    }
    // The sprints of the scenario: `<sprint Sprint 1>` (E6-2, D55).
    for (name, id) in world.sprint_ids.clone() {
        body = body.replace(&format!("<sprint {name}>"), &id);
    }
    // And its versions: `<versión 1.0>` (E7-1, D84).
    for (name, id) in world.version_ids.clone() {
        body = body.replace(&format!("<versión {name}>"), &id);
    }
    let other = Id::new_v7(world.ports.clock.now()).to_string();
    body.replace("<33 letras>", &"a".repeat(33))
        .replace("<otro uuid>", &other)
}

/// Sends a body of the scenario, with the identifiers it names in place.
pub(crate) async fn send_body(
    world: &mut HttpWorld,
    username: &str,
    method: Method,
    path: String,
    body: &str,
) -> Answer {
    let body = edit_body(world, body).await;
    let call = Call {
        body: Some(serde_json::from_str(&body).unwrap()),
        ..Call::new(method, path)
    };
    send_from(world, username, call).await
}

async fn send_edit(world: &mut HttpWorld, username: &str, path: String, body: String) {
    world.last = Some(send_body(world, username, Method::PUT, path, &body).await);
}

#[when(
    regex = r#"^"([^"]+)" edita en el proyecto "([^"]+)" la tarea "([^"]+)" con el cuerpo (.+)$"#
)]
async fn edits_issue(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_key: String,
    body: String,
) {
    let path = format!(
        "{}/{}",
        issues_path(world, &key),
        issue_id_of(world, &issue_key)
    );
    send_edit(world, &username, path, body).await;
}

#[when(
    regex = r#"^"([^"]+)" edita en el proyecto "([^"]+)" la tarea con el identificador "([^"]+)" y el cuerpo (.+)$"#
)]
async fn edits_issue_with_id(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_id: String,
    body: String,
) {
    let path = format!("{}/{}", issues_path(world, &key), issue_id);
    send_edit(world, &username, path, body).await;
}

#[then(expr = "la tarea de la respuesta está en la revisión {int}")]
async fn answer_revision(world: &mut HttpWorld, revision: u64) {
    assert_eq!(last_json(world)["revision"], json!(revision));
}

#[then(expr = "la tarea de la respuesta tiene prioridad {string} y {int} puntos")]
async fn answer_priority(world: &mut HttpWorld, priority: String, points: u32) {
    let json = last_json(world);
    assert_eq!(json["priority"], json!(priority));
    assert_eq!(json["points"], json!(points));
}

#[then(expr = "la tarea de la respuesta tiene la épica {string}")]
async fn answer_epic(world: &mut HttpWorld, key: String) {
    assert_eq!(
        last_json(world)["parent_id"],
        json!(issue_id_of(world, &key))
    );
}

#[then(expr = "la tarea de la respuesta tiene las etiquetas {string} y {string}")]
async fn answer_labels(world: &mut HttpWorld, one: String, other: String) {
    assert_eq!(last_json(world)["labels"], json!([one, other]));
}

#[then(expr = "la tarea de la respuesta tiene las fechas {string} y {string}")]
async fn answer_dates(world: &mut HttpWorld, start: String, due: String) {
    let json = last_json(world);
    assert_eq!(json["start_date"], json!(start));
    assert_eq!(json["due_date"], json!(due));
}

#[then(expr = "la tarea de la respuesta está asignada a {string}")]
async fn answer_assignee(world: &mut HttpWorld, username: String) {
    let account = account_id_text(world, &username).await;
    assert_eq!(last_json(world)["assignee_id"], json!(account));
}

#[then(
    expr = "la tarea {string} del proyecto {string} es una tarea de tipo {string} con el título {string} y la revisión {int}"
)]
async fn issue_unchanged(
    world: &mut HttpWorld,
    issue_key: String,
    key: String,
    issue_type: String,
    title: String,
    revision: u64,
) {
    let call = Call::new(Method::GET, issues_path(world, &key));
    let answer = send_from(world, "sara", call).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let json = answer.json.expect("a JSON body");
    let issue = json["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .find(|issue| issue["key"] == json!(issue_key))
        .unwrap_or_else(|| panic!("no issue {issue_key:?} in the answer"));
    assert_eq!(issue["type"], json!(issue_type));
    assert_eq!(issue["title"], json!(title));
    assert_eq!(issue["revision"], json!(revision));
}

// Moving issues (E4-3, D47)

/// Sends a move of the issue with that path, with `from` and `to` already
/// as identifiers (or whatever text the scenario sends).
pub(crate) async fn send_move(
    world: &mut HttpWorld,
    username: &str,
    path: String,
    body: Value,
) -> Answer {
    let call = Call {
        body: Some(body),
        ..Call::new(Method::PUT, format!("{path}/status"))
    };
    send_from(world, username, call).await
}

pub(crate) fn issue_path(world: &HttpWorld, key: &str, issue_key: &str) -> String {
    format!(
        "{}/{}",
        issues_path(world, key),
        issue_id_of(world, issue_key)
    )
}

/// Moves the issue of the project `key` from the status `from` of the
/// project of the issue to the status `to` of `to_project`.
async fn move_issue(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    issue_key: &str,
    from: &str,
    to: (&str, &str),
) -> Answer {
    let issue_project = issue_key.rsplit_once('-').expect("an issue key").0;
    let body = json!({
        "from": status_id_of(world, issue_project, from).await,
        "to": status_id_of(world, to.1, to.0).await,
    });
    let path = issue_path(world, key, issue_key);
    send_move(world, username, path, body).await
}

#[when(expr = "{string} mueve en el proyecto {string} la tarea {string} de {string} a {string}")]
async fn moves_issue(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_key: String,
    from: String,
    to: String,
) {
    let issue_project = issue_key
        .rsplit_once('-')
        .expect("an issue key")
        .0
        .to_owned();
    let answer = move_issue(
        world,
        &username,
        &key,
        &issue_key,
        &from,
        (&to, &issue_project),
    )
    .await;
    world.last = Some(answer);
}

#[given(
    expr = "que {string} movió en el proyecto {string} la tarea {string} de {string} a {string}"
)]
async fn moved_issue(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_key: String,
    from: String,
    to: String,
) {
    let answer = move_issue(world, &username, &key, &issue_key, &from, (&to, &key)).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
}

#[when(
    expr = "{string} mueve en el proyecto {string} la tarea {string} de {string} al estado {string} del proyecto {string}"
)]
async fn moves_issue_to_status_of(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_key: String,
    from: String,
    to: String,
    to_project: String,
) {
    let answer = move_issue(
        world,
        &username,
        &key,
        &issue_key,
        &from,
        (&to, &to_project),
    )
    .await;
    world.last = Some(answer);
}

#[given(
    regex = r#"^que "([^"]+)" mueve en el proyecto "([^"]+)" la tarea "([^"]+)" con el cuerpo (.+)$"#
)]
#[when(
    regex = r#"^"([^"]+)" mueve en el proyecto "([^"]+)" la tarea "([^"]+)" con el cuerpo (.+)$"#
)]
async fn moves_issue_with_body(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_key: String,
    body: String,
) {
    let mut body = body;
    let issue_ids: Vec<(String, String)> = world
        .issue_ids
        .iter()
        .map(|(key, id)| (format!("<{key}>"), id.clone()))
        .collect();
    for (placeholder, id) in issue_ids {
        body = body.replace(&placeholder, &id);
    }
    for name in ["Por hacer", "En curso", "Hecho"] {
        let id = status_id_of(world, &key, name).await;
        body = body.replace(&format!("<{name}>"), &id);
    }
    // And any other status of the workflow.
    for status in stored_workflow(world, &key).await.statuses() {
        let id = status.id().as_id().to_string();
        body = body.replace(&format!("<{}>", status.name().as_str()), &id);
    }
    let other = Id::new_v7(world.ports.clock.now()).to_string();
    let body: Value = serde_json::from_str(&body.replace("<otro uuid>", &other)).unwrap();
    let path = issue_path(world, &key, &issue_key);
    world.last = Some(send_move(world, &username, path, body).await);
}

#[when(
    expr = "{string} mueve en el proyecto {string} la tarea con el identificador {string} de {string} a {string}"
)]
async fn moves_issue_with_id(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_id: String,
    from: String,
    to: String,
) {
    let body = json!({
        "from": status_id_of(world, &key, &from).await,
        "to": status_id_of(world, &key, &to).await,
    });
    let path = format!("{}/{}", issues_path(world, &key), issue_id);
    world.last = Some(send_move(world, &username, path, body).await);
}

#[then(expr = "la tarea {string} del proyecto {string} está en el estado {string}")]
async fn stored_issue_in_status(
    world: &mut HttpWorld,
    issue_key: String,
    key: String,
    name: String,
) {
    let status = status_id_of(world, &key, &name).await;
    let call = Call::new(Method::GET, issues_path(world, &key));
    let answer = send_from(world, "luis", call).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let json = answer.json.expect("a JSON body");
    let issue = json["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .find(|issue| issue["key"] == json!(issue_key))
        .unwrap_or_else(|| panic!("no issue {issue_key:?} in the answer"))
        .clone();
    assert_eq!(issue["status_id"], json!(status));
}

// Deleting issues (E4-8, D48)

async fn delete_issue(world: &mut HttpWorld, username: &str, path: String) -> Answer {
    send_from(world, username, Call::new(Method::DELETE, path)).await
}

#[when(expr = "{string} elimina en el proyecto {string} la tarea {string}")]
async fn deletes_issue(world: &mut HttpWorld, username: String, key: String, issue_key: String) {
    let path = issue_path(world, &key, &issue_key);
    world.last = Some(delete_issue(world, &username, path).await);
}

#[given(expr = "que {string} eliminó en el proyecto {string} la tarea {string}")]
async fn deleted_issue(world: &mut HttpWorld, username: String, key: String, issue_key: String) {
    let path = issue_path(world, &key, &issue_key);
    let answer = delete_issue(world, &username, path).await;
    assert_eq!(answer.status, 204, "{}", answer.text);
}

#[when(expr = "{string} elimina en el proyecto {string} la tarea con el identificador {string}")]
async fn deletes_issue_with_id(
    world: &mut HttpWorld,
    username: String,
    key: String,
    issue_id: String,
) {
    let path = format!("{}/{}", issues_path(world, &key), issue_id);
    world.last = Some(delete_issue(world, &username, path).await);
}

#[given(
    expr = "que {string} creó en el proyecto {string} una historia de la épica {string} con el título {string}"
)]
async fn created_story_of(
    world: &mut HttpWorld,
    username: String,
    key: String,
    epic: String,
    title: String,
) {
    let body = json!({
        "type": "story",
        "title": title,
        "parent_id": issue_id_of(world, &epic),
    });
    let answer = create_issue(world, &username, &key, body).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[then(expr = "el proyecto {string} ya no tiene la tarea {string}")]
async fn project_lacks_issue(world: &mut HttpWorld, key: String, issue_key: String) {
    let deleted = last(world);
    assert!(
        deleted.text.is_empty(),
        "a 204 has no body: {}",
        deleted.text
    );
    let call = Call::new(Method::GET, issues_path(world, &key));
    let answer = send_from(world, "luis", call).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let json = answer.json.expect("a JSON body");
    let keys: Vec<&str> = json["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .map(|issue| issue["key"].as_str().expect("a key"))
        .collect();
    assert!(!keys.contains(&issue_key.as_str()), "{keys:?}");
}

// Sprints (E6-1)

pub(crate) fn sprints_path(world: &HttpWorld, key: &str) -> String {
    format!("{}/sprints", project_path(world, key))
}

fn sprint_path(world: &HttpWorld, key: &str, name: &str) -> String {
    let sprint = world
        .sprint_ids
        .get(name)
        .unwrap_or_else(|| panic!("no sprint {name:?} was created"));
    format!("{}/{sprint}", sprints_path(world, key))
}

fn expand_sprint_body(body: &str) -> Value {
    let expanded = body
        .replace("<65 caracteres>", &"a".repeat(65))
        .replace("<1001 caracteres>", &"a".repeat(1001));
    serde_json::from_str(&expanded).unwrap_or_else(|error| panic!("invalid scenario body: {error}"))
}

pub(crate) async fn create_sprint(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    body: &str,
) -> Answer {
    let call = Call {
        body: Some(expand_sprint_body(body)),
        ..Call::new(Method::POST, sprints_path(world, key))
    };
    let answer = send_from(world, username, call).await;
    if answer.status == 201
        && let Some(json) = &answer.json
        && let (Some(name), Some(id)) = (json["name"].as_str(), json["sprint_id"].as_str())
    {
        world.sprint_ids.insert(name.to_owned(), id.to_owned());
    }
    answer
}

async fn edit_sprint(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    name: &str,
    body: &str,
) -> Answer {
    let path = sprint_path(world, key, name);
    let call = Call {
        body: Some(expand_sprint_body(body)),
        ..Call::new(Method::PUT, path)
    };
    send_from(world, username, call).await
}

pub(crate) async fn start_sprint(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    name: &str,
    revision: u64,
) -> Answer {
    let path = format!("{}/start", sprint_path(world, key, name));
    let call = Call {
        body: Some(json!({ "revision": revision })),
        ..Call::new(Method::POST, path)
    };
    send_from(world, username, call).await
}

#[given(
    expr = "que el proyecto {string} tiene un sprint planificado llamado {string} con inicio {string} y fin {string}"
)]
async fn project_has_planned_sprint(
    world: &mut HttpWorld,
    key: String,
    name: String,
    start_date: String,
    end_date: String,
) {
    let body = format!(
        r#"{{"name":{},"start_date":{},"end_date":{}}}"#,
        json!(name),
        json!(start_date),
        json!(end_date)
    );
    let answer = create_sprint(world, "luis", &key, &body).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

async fn given_sprint_created(world: &mut HttpWorld, username: &str, key: &str, name: &str) {
    let body = format!(r#"{{"name":{}}}"#, json!(name));
    let answer = create_sprint(world, username, key, &body).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[given(expr = "que {string} creó en el proyecto {string} el sprint {string} en la revisión {int}")]
async fn created_sprint_at_revision(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    revision: u64,
) {
    given_sprint_created(world, &username, &key, &name).await;
    assert_eq!(revision, 1, "a newly created sprint starts at revision 1");
}

#[given(expr = "que {string} creó en el proyecto {string} el sprint {string}")]
async fn created_sprint(world: &mut HttpWorld, username: String, key: String, name: String) {
    given_sprint_created(world, &username, &key, &name).await;
}

#[given("que el sprint ya se editó y quedó en la revisión 2")]
async fn sprint_was_edited(world: &mut HttpWorld) {
    let answer = edit_sprint(
        world,
        "luis",
        "APP",
        "Sprint 1",
        r#"{"revision":1,"name":"Sprint 1 editado"}"#,
    )
    .await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    assert_eq!(answer.json.unwrap()["revision"], 2);
}

#[given(expr = "que el proyecto {string} tiene un sprint cerrado llamado {string}")]
async fn project_has_closed_sprint(world: &mut HttpWorld, key: String, name: String) {
    let organization = PlanningOrganizationId::new(organization(world).parse().unwrap());
    let project = PlanningProjectId::new(
        world
            .projects
            .get(&key)
            .expect("the project exists")
            .parse()
            .unwrap(),
    );
    let actor = PlanningAccountId::new(account_id_text(world, "luis").await.parse().unwrap());
    let sprint_id = SprintId::new(world.ports.ids.generate());
    let event_id = world.ports.ids.generate();
    let now = world.ports.clock.now();
    let sprint_name = SprintName::new(&name).unwrap();
    let sprint = Sprint::restore(
        sprint_id,
        organization,
        project,
        sprint_name.clone(),
        None,
        None,
        None,
        SprintState::Closed,
        1,
        now,
        now,
    );
    let event = SprintEvent::SprintCreated {
        event_id,
        organization_id: organization,
        project_id: project,
        sprint_id,
        name: sprint_name,
        start_date: None,
        end_date: None,
        account_id: actor,
        occurred_at: now,
    };
    world.ports.sprints.create(sprint, event).await.unwrap();
    world.sprint_ids.insert(name, sprint_id.as_id().to_string());
}

#[given(expr = "que el proyecto {string} tiene el sprint activo {string} con fechas")]
async fn project_has_active_sprint(world: &mut HttpWorld, key: String, name: String) {
    let organization = PlanningOrganizationId::new(organization(world).parse().unwrap());
    let project = PlanningProjectId::new(
        world
            .projects
            .get(&key)
            .expect("the project exists")
            .parse()
            .unwrap(),
    );
    let actor = PlanningAccountId::new(account_id_text(world, "luis").await.parse().unwrap());
    let sprint_id = SprintId::new(world.ports.ids.generate());
    let event_id = world.ports.ids.generate();
    let now = world.ports.clock.now();
    let sprint_name = SprintName::new(&name).unwrap();
    let start_date = SprintDate::parse("2026-12-01").unwrap();
    let end_date = SprintDate::parse("2026-12-14").unwrap();
    let sprint = Sprint::restore(
        sprint_id,
        organization,
        project,
        sprint_name.clone(),
        None,
        Some(start_date),
        Some(end_date),
        SprintState::Active,
        1,
        now,
        now,
    );
    let event = SprintEvent::SprintCreated {
        event_id,
        organization_id: organization,
        project_id: project,
        sprint_id,
        name: sprint_name,
        start_date: Some(start_date),
        end_date: Some(end_date),
        account_id: actor,
        occurred_at: now,
    };
    world.ports.sprints.create(sprint, event).await.unwrap();
    world.sprint_ids.insert(name, sprint_id.as_id().to_string());
}

#[when(regex = r#"^"([^\"]+)" crea en el proyecto "([^\"]+)" un sprint con el cuerpo (.+)$"#)]
async fn creates_sprint(world: &mut HttpWorld, username: String, key: String, body: String) {
    world.last = Some(create_sprint(world, &username, &key, &body).await);
}

#[when(
    regex = r#"^"([^\"]+)" envía un cuerpo JSON mal formado para crear un sprint en el proyecto "([^\"]+)"$"#
)]
async fn sends_malformed_sprint_body(world: &mut HttpWorld, username: String, key: String) {
    let call = Call {
        raw_body: Some("{\"name\":".to_owned()),
        ..Call::new(Method::POST, sprints_path(world, &key))
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} lista los sprints del proyecto {string}")]
async fn lists_sprints(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::GET, sprints_path(world, &key));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(regex = r#"^"([^\"]+)" edita el sprint en el proyecto "([^\"]+)" con el cuerpo (.+)$"#)]
async fn edits_sprint_with_body(
    world: &mut HttpWorld,
    username: String,
    key: String,
    body: String,
) {
    world.last = Some(edit_sprint(world, &username, &key, "Sprint 1", &body).await);
}

#[when(expr = "{string} edita el sprint en el proyecto {string} con la revisión {int}")]
async fn edits_sprint_with_revision(
    world: &mut HttpWorld,
    username: String,
    key: String,
    revision: u64,
) {
    let body = format!(r#"{{"revision":{revision},"name":"Cambio obsoleto"}}"#);
    world.last = Some(edit_sprint(world, &username, &key, "Sprint 1", &body).await);
}

#[when(expr = "{string} edita el sprint cerrado en el proyecto {string}")]
async fn edits_closed_sprint(world: &mut HttpWorld, username: String, key: String) {
    let body = r#"{"revision":1,"name":"Sprint cerrado"}"#;
    world.last = Some(edit_sprint(world, &username, &key, "Sprint cerrado", body).await);
}

#[when(expr = "{string} edita en el proyecto {string} el sprint de {string}")]
async fn edits_sprint_from_another_project(
    world: &mut HttpWorld,
    username: String,
    key: String,
    other_key: String,
) {
    let id = world
        .sprint_ids
        .get("Sprint WEB")
        .unwrap_or_else(|| panic!("no sprint in {other_key:?}"))
        .clone();
    let call = Call {
        body: Some(json!({"revision": 1, "name": "No pertenece"})),
        ..Call::new(Method::PUT, format!("{}/{}", sprints_path(world, &key), id))
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} edita en el proyecto {string} el sprint con identificador {string}")]
async fn edits_sprint_with_invalid_id(
    world: &mut HttpWorld,
    username: String,
    key: String,
    id: String,
) {
    let call = Call {
        body: Some(json!({"revision": 1, "name": "No existe"})),
        ..Call::new(Method::PUT, format!("{}/{}", sprints_path(world, &key), id))
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} inicia el sprint {string} en el proyecto {string} con revisión {int}")]
async fn starts_sprint(
    world: &mut HttpWorld,
    username: String,
    name: String,
    key: String,
    revision: u64,
) {
    world.last = Some(start_sprint(world, &username, &key, &name, revision).await);
}

#[when(expr = "{string} inicia en el proyecto {string} el sprint de {string} con revisión {int}")]
async fn starts_sprint_from_another_project(
    world: &mut HttpWorld,
    username: String,
    key: String,
    other_key: String,
    revision: u64,
) {
    let id = world
        .sprint_ids
        .get("Sprint WEB")
        .unwrap_or_else(|| panic!("no sprint in {other_key:?}"));
    let call = Call {
        body: Some(json!({ "revision": revision })),
        ..Call::new(
            Method::POST,
            format!("{}/{id}/start", sprints_path(world, &key)),
        )
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} inicia en el proyecto {string} el sprint con identificador {string}")]
async fn starts_sprint_with_invalid_id(
    world: &mut HttpWorld,
    username: String,
    key: String,
    id: String,
) {
    let call = Call {
        body: Some(json!({ "revision": 1 })),
        ..Call::new(
            Method::POST,
            format!("{}/{id}/start", sprints_path(world, &key)),
        )
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} inicia el sprint {string} en el proyecto {string} sin enviar revisión")]
async fn starts_sprint_without_revision(
    world: &mut HttpWorld,
    username: String,
    name: String,
    key: String,
) {
    let path = format!("{}/start", sprint_path(world, &key, &name));
    let call = Call {
        body: Some(json!({})),
        ..Call::new(Method::POST, path)
    };
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} edita el sprint activo en el proyecto {string} con fechas ausentes")]
async fn edits_active_sprint_without_dates(world: &mut HttpWorld, username: String, key: String) {
    let answer = edit_sprint(
        world,
        &username,
        &key,
        "Sprint 1",
        r#"{"revision":1,"name":"Sprint 1","goal":null,"start_date":null,"end_date":null}"#,
    )
    .await;
    world.last = Some(answer);
}

#[then("el sprint de la respuesta tiene todos los campos previstos")]
async fn answer_has_sprint_fields(world: &mut HttpWorld) {
    let json = last_json(world);
    let object = json.as_object().expect("a sprint object");
    assert_eq!(object.len(), 9);
    for field in [
        "sprint_id",
        "name",
        "goal",
        "start_date",
        "end_date",
        "state",
        "revision",
        "created_at",
        "updated_at",
    ] {
        assert!(
            object.contains_key(field),
            "missing {field:?} in {object:?}"
        );
    }
    assert_identifier(json["sprint_id"].as_str().unwrap());
    assert!(json["created_at"].is_string());
    assert!(json["updated_at"].is_string());
}

#[then(expr = "el sprint de la respuesta tiene el nombre {string} y el objetivo {string}")]
async fn answer_has_sprint_name_and_goal(world: &mut HttpWorld, name: String, goal: String) {
    let json = last_json(world);
    assert_eq!(json["name"], json!(name));
    assert_eq!(json["goal"], json!(goal));
}

#[then(expr = "el sprint de la respuesta tiene las fechas {string} y {string}")]
async fn answer_has_sprint_dates(world: &mut HttpWorld, start: String, end: String) {
    let json = last_json(world);
    assert_eq!(json["start_date"], json!(start));
    assert_eq!(json["end_date"], json!(end));
}

#[then(expr = "el sprint de la respuesta tiene el estado {string} y revisión {int}")]
async fn answer_has_sprint_state_and_revision(world: &mut HttpWorld, state: String, revision: u64) {
    let json = last_json(world);
    assert_eq!(json["state"], json!(state));
    assert_eq!(json["revision"], json!(revision));
}

#[then(expr = "el sprint de la respuesta tiene objetivo, inicio y fin {string}")]
async fn answer_has_null_sprint_fields(world: &mut HttpWorld, null: String) {
    assert_eq!(null, "null");
    let json = last_json(world);
    assert!(json["goal"].is_null());
    assert!(json["start_date"].is_null());
    assert!(json["end_date"].is_null());
}

#[then(expr = "el servidor responde {int} con el objeto {string}")]
async fn server_answers_with_collection(world: &mut HttpWorld, status: u16, field: String) {
    let answer = last(world);
    assert_eq!(answer.status, status, "{}", answer.text);
    assert!(last_json(world)[&field].is_array());
}

#[then("el primer sprint tiene todos los campos previstos")]
async fn first_sprint_has_fields(world: &mut HttpWorld) {
    let first = &last_json(world)["sprints"]
        .as_array()
        .expect("a sprint list")[0];
    let object = first.as_object().expect("a sprint object");
    assert_eq!(object.len(), 9);
    for field in [
        "sprint_id",
        "name",
        "goal",
        "start_date",
        "end_date",
        "state",
        "revision",
        "created_at",
        "updated_at",
    ] {
        assert!(object.contains_key(field), "missing {field:?}");
    }
}

#[then(expr = "el estado del primer sprint está en {string}")]
async fn first_sprint_state_is_snake_case(world: &mut HttpWorld, case: String) {
    assert_eq!(case, "snake_case");
    let state = last_json(world)["sprints"][0]["state"]
        .as_str()
        .expect("a sprint state");
    assert!(matches!(state, "planned" | "active" | "closed"));
}

#[then(expr = "el sprint de la respuesta tiene el nombre {string} y revisión {int}")]
async fn answer_has_sprint_name_and_revision(world: &mut HttpWorld, name: String, revision: u64) {
    assert_eq!(last_json(world)["name"], json!(name));
    assert_eq!(last_json(world)["revision"], json!(revision));
}

#[then(expr = "el sprint de la respuesta tiene el estado {string}")]
async fn answer_has_sprint_state(world: &mut HttpWorld, state: String) {
    assert_eq!(last_json(world)["state"], json!(state));
}

// The sprint of an issue (E6-2, D55)

#[given(
    expr = "que {string} creó en el proyecto {string} una subtarea con el título {string} bajo la tarea {string}"
)]
async fn created_subtask(
    world: &mut HttpWorld,
    username: String,
    key: String,
    title: String,
    parent: String,
) {
    let body = json!({
        "type": "subtask",
        "title": title,
        "parent_id": issue_id_of(world, &parent),
    });
    let answer = create_issue(world, &username, &key, body).await;
    assert_eq!(answer.status, 201, "{}", answer.text);
}

#[given(
    expr = "que {string} planificó la tarea {string} del proyecto {string} en el sprint {string}"
)]
async fn planned_issue(
    world: &mut HttpWorld,
    username: String,
    issue_key: String,
    key: String,
    sprint: String,
) {
    plan_issue(world, &username, &issue_key, &key, &sprint).await;
    let answer = last(world);
    assert_eq!(answer.status, 200, "{}", answer.text);
}

/// The issues of the project as `username` reads them from the API.
pub(crate) async fn list_issues(world: &mut HttpWorld, username: &str, key: &str) -> Vec<Value> {
    let call = Call::new(Method::GET, issues_path(world, key));
    let answer = send_from(world, username, call).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    answer.json.expect("a JSON body")["issues"]
        .as_array()
        .expect("a list of issues")
        .clone()
}

/// Puts an issue in a sprint through the edit of its fields, as the form
/// of the panel does (E6-2, D55), from the revision just read; the answer
/// is the last one.
pub(crate) async fn plan_issue(
    world: &mut HttpWorld,
    username: &str,
    issue_key: &str,
    key: &str,
    sprint: &str,
) {
    let list = Call::new(Method::GET, issues_path(world, key));
    let answer = send_from(world, username, list).await;
    let issue = answer.json.as_ref().expect("a list of issues")["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .find(|issue| issue["key"] == json!(issue_key))
        .expect("the issue is listed")
        .clone();
    let body = json!({
        "revision": issue["revision"],
        "title": issue["title"],
        "parent_id": issue["parent_id"],
        "sprint_id": sprint_id_of(world, sprint),
    });
    let path = format!(
        "{}/{}",
        issues_path(world, key),
        issue_id_of(world, issue_key)
    );
    send_edit(world, username, path, body.to_string()).await;
}

pub(crate) fn sprint_id_of(world: &HttpWorld, name: &str) -> String {
    world
        .sprint_ids
        .get(name)
        .unwrap_or_else(|| panic!("no sprint named {name:?}"))
        .clone()
}

#[then(expr = "la tarea de la respuesta está en el sprint {string}")]
async fn answer_in_sprint(world: &mut HttpWorld, sprint: String) {
    let sprint = sprint_id_of(world, &sprint);
    assert_eq!(last_json(world)["sprint_id"], json!(sprint));
}

#[then("la tarea de la respuesta no tiene sprint")]
async fn answer_without_sprint(world: &mut HttpWorld) {
    assert_eq!(last_json(world)["sprint_id"], Value::Null);
}

fn listed_issue<'a>(world: &'a HttpWorld, key: &str) -> &'a Value {
    last_json(world)["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .find(|issue| issue["key"] == json!(key))
        .unwrap_or_else(|| panic!("{key} is not listed"))
}

#[then(expr = "la tarea {string} de la lista está en el sprint {string}")]
async fn listed_in_sprint(world: &mut HttpWorld, key: String, sprint: String) {
    let sprint = sprint_id_of(world, &sprint);
    assert_eq!(listed_issue(world, &key)["sprint_id"], json!(sprint));
}

#[then(expr = "la tarea {string} de la lista no tiene sprint")]
async fn listed_without_sprint(world: &mut HttpWorld, key: String) {
    assert_eq!(listed_issue(world, &key)["sprint_id"], Value::Null);
}

// What blocks an issue (E4-9, D78)

/// Whether the issue of the API is blocked by exactly those of «APP-1, APP-2».
fn assert_blocked_by(world: &HttpWorld, issue: &Value, keys: &str) {
    let mut expected: Vec<String> = keys
        .split(", ")
        .map(|key| issue_id_of(world, key))
        .collect();
    expected.sort_unstable();
    assert_eq!(issue["blocked_by"], json!(expected));
}

#[then(expr = "a la tarea de la respuesta la bloquean {string}")]
async fn answer_blocked_by(world: &mut HttpWorld, keys: String) {
    assert_blocked_by(world, last_json(world), &keys);
}

#[then("a la tarea de la respuesta no la bloquea ninguna")]
async fn answer_not_blocked(world: &mut HttpWorld) {
    assert_eq!(last_json(world)["blocked_by"], json!([]));
}

#[then(expr = "a la tarea {string} de la lista la bloquean {string}")]
async fn listed_blocked_by(world: &mut HttpWorld, key: String, keys: String) {
    assert_blocked_by(world, listed_issue(world, &key), &keys);
}

#[then(expr = "a la tarea {string} de la lista no la bloquea ninguna")]
async fn listed_not_blocked(world: &mut HttpWorld, key: String) {
    assert_eq!(listed_issue(world, &key)["blocked_by"], json!([]));
}

#[then(expr = "la última entrada del historial cambia {string} a la tarea {string}")]
async fn last_entry_changes_to(world: &mut HttpWorld, field: String, key: String) {
    let entries = last_json(world)["entries"].as_array().expect("a history");
    let last = entries.last().expect("an entry");
    assert_eq!(last["field"], json!(field), "{last}");
    assert_eq!(last["old_value"], Value::Null, "{last}");
    assert_eq!(last["new_value"], json!(issue_id_of(world, &key)), "{last}");
}

// Closing a sprint (E6-3, D56)

pub(crate) async fn close_sprint(
    world: &mut HttpWorld,
    username: &str,
    key: &str,
    name: &str,
    body: Value,
) -> Answer {
    let path = format!("{}/close", sprint_path(world, key, name));
    let call = Call {
        body: Some(body),
        ..Call::new(Method::POST, path)
    };
    send_from(world, username, call).await
}

pub(crate) fn close_body(
    world: &HttpWorld,
    revision: u64,
    destination: &str,
    move_to: &str,
) -> Value {
    let move_to = (destination != "al backlog").then(|| sprint_id_of(world, move_to));
    json!({ "revision": revision, "move_to": move_to })
}

#[when(
    regex = r#"^"([^"]+)" cierra en el proyecto "([^"]+)" el sprint "([^"]+)" con revisión (\d+) llevando lo pendiente (al backlog|a "([^"]+)")$"#
)]
async fn closes_sprint(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    revision: u64,
    destination: String,
    move_to: String,
) {
    let body = close_body(world, revision, &destination, &move_to);
    world.last = Some(close_sprint(world, &username, &key, &name, body).await);
}

#[given(
    regex = r#"^que "([^"]+)" cerró en el proyecto "([^"]+)" el sprint "([^"]+)" llevando lo pendiente (al backlog|a "([^"]+)")$"#
)]
async fn closed_sprint(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    destination: String,
    move_to: String,
) {
    let body = close_body(world, 1, &destination, &move_to);
    let answer = close_sprint(world, &username, &key, &name, body).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
}

#[when(
    regex = r#"^"([^"]+)" cierra en el proyecto "([^"]+)" el sprint "([^"]+)" con el cuerpo (.+)$"#
)]
async fn closes_sprint_with_body(
    world: &mut HttpWorld,
    username: String,
    key: String,
    name: String,
    body: String,
) {
    let body = edit_body(world, &body).await;
    let body: Value = serde_json::from_str(&body).unwrap();
    world.last = Some(close_sprint(world, &username, &key, &name, body).await);
}

/// The issue as the list of the project answers it now.
pub(crate) async fn read_issue(world: &mut HttpWorld, key: &str, issue_key: &str) -> Value {
    let call = Call::new(Method::GET, issues_path(world, key));
    let answer = send_from(world, "luis", call).await;
    answer.json.as_ref().expect("a list of issues")["issues"]
        .as_array()
        .expect("a list of issues")
        .iter()
        .find(|issue| issue["key"] == json!(issue_key))
        .unwrap_or_else(|| panic!("{issue_key} is not listed"))
        .clone()
}

#[then(expr = "la tarea {string} del proyecto {string} está en el sprint {string}")]
async fn issue_in_sprint(world: &mut HttpWorld, issue_key: String, key: String, sprint: String) {
    let sprint = sprint_id_of(world, &sprint);
    assert_eq!(
        read_issue(world, &key, &issue_key).await["sprint_id"],
        json!(sprint)
    );
}

#[then(expr = "la tarea {string} del proyecto {string} no tiene sprint")]
async fn issue_without_sprint(world: &mut HttpWorld, issue_key: String, key: String) {
    assert_eq!(
        read_issue(world, &key, &issue_key).await["sprint_id"],
        Value::Null
    );
}

// Changing and deleting a project (E2-3, E2-4, D68).

/// The revision a project has now, as its admin read it.
async fn project_revision(world: &mut HttpWorld, username: &str, key: &str) -> u64 {
    let answer = open_project(world, username, key).await;
    answer
        .json
        .as_ref()
        .and_then(|json| json["revision"].as_u64())
        // Whoever may not open it sends any.
        .unwrap_or(1)
}

async fn edit_project(world: &mut HttpWorld, username: &str, key: &str, body: Value) -> Answer {
    let call = Call {
        body: Some(body),
        ..Call::new(Method::PUT, project_path(world, key))
    };
    send_from(world, username, call).await
}

#[when(
    expr = "{string} cambia el proyecto {string} al nombre {string}, la clave {string} y la descripción {string}"
)]
#[given(
    expr = "que {string} ya cambió el proyecto {string} al nombre {string}, la clave {string} y la descripción {string}"
)]
async fn edits_project(
    world: &mut HttpWorld,
    username: String,
    project: String,
    name: String,
    key: String,
    description: String,
) {
    let revision = project_revision(world, &username, &project).await;
    let body = json!({
        "name": name,
        "key": key,
        "description": description,
        "revision": revision,
    });
    world.last = Some(edit_project(world, &username, &project, body).await);
}

#[when(expr = "{string} cambia el proyecto {string} con una descripción de {int} caracteres")]
async fn edits_with_long_description(
    world: &mut HttpWorld,
    username: String,
    project: String,
    length: usize,
) {
    let body = json!({
        "name": "Tienda",
        "key": project,
        "description": "a".repeat(length),
        "revision": 1,
    });
    world.last = Some(edit_project(world, &username, &project, body).await);
}

#[when(expr = "{string} cambia el proyecto {string} con la revisión {int}")]
async fn edits_with_revision(
    world: &mut HttpWorld,
    username: String,
    project: String,
    revision: u32,
) {
    // Without a description: it may be missing.
    let body = json!({ "name": "Otro nombre", "key": project, "revision": revision });
    world.last = Some(edit_project(world, &username, &project, body).await);
}

#[then(expr = "la respuesta trae la descripción {string} y la revisión {int}")]
async fn answer_has_description(world: &mut HttpWorld, description: String, revision: u32) {
    let json = last_json(world);
    assert_eq!(json["description"], description);
    assert_eq!(json["revision"], revision);
}

#[when(expr = "{string} abre el proyecto por la clave {string}")]
async fn opens_project_by_key(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::GET, format!("{}/{key}", projects_path(world)));
    world.last = Some(send_from(world, &username, call).await);
}

#[when(expr = "{string} borra el proyecto {string}")]
async fn deletes_project(world: &mut HttpWorld, username: String, key: String) {
    let call = Call::new(Method::DELETE, project_path(world, &key));
    world.last = Some(send_from(world, &username, call).await);
}
