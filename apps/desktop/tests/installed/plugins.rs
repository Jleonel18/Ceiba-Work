//! The plugins that are downloaded, with the installed application (E11-5,
//! D93). What a person would press in the window is asked here of the API of
//! the desktop, over the same data, while the application is closed.

use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, to_bytes};
use ceiba_desktop::app::desktop_router;
use ceiba_desktop::backups::Workspace;
use ceiba_desktop::{DESKTOP_ORIGIN, plugins::Programs};
use ceiba_wiring::{DeliveryWaker, WebInterface};
use cucumber::{given, then, when};
use http::header::{CONTENT_TYPE, HOST, ORIGIN};
use http::{Method, Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt as _;

use crate::{InstalledWorld, PATIENCE};

/// Where the programs ask instead of github.com: the application passes its
/// environment on to them.
pub const GITHUB: &str = "CEIBA_GITHUB_API_URL";

/// The questions the pretended GitHub received.
fn questions() -> &'static Mutex<Vec<String>> {
    static QUESTIONS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    QUESTIONS.get_or_init(Mutex::default)
}

/// Answers as GitHub does, at the address the variable says, about an empty
/// repository.
pub fn pretend_to_be_github() {
    let address = std::env::var(GITHUB).unwrap();
    let listener = TcpListener::bind(address.strip_prefix("http://").unwrap()).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = BufReader::new(stream.unwrap());
            let mut length = 0;
            let mut line = String::new();
            while stream.read_line(&mut line).unwrap_or(0) > 0 && !line.trim().is_empty() {
                if let Some((name, value)) = line.trim().split_once(": ")
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.parse().unwrap();
                }
                line.clear();
            }
            let mut body = vec![0; length];
            stream.read_exact(&mut body).unwrap();
            let question = String::from_utf8(body).unwrap();
            let none = json!({"nodes": [], "pageInfo": {"hasNextPage": false, "endCursor": null}});
            let answer = json!({"data": {"repository": {
                "nameWithOwner": "acme/tienda",
                "pullRequests": none,
                "defaultBranchRef": null,
                "refs": none,
            }}})
            .to_string();
            questions().lock().unwrap().push(question);
            let _ = write!(
                stream.get_mut(),
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{answer}",
                answer.len()
            );
        }
    });
}

impl InstalledWorld {
    fn data(&self) -> PathBuf {
        self.home.as_ref().unwrap().data()
    }

    /// The programs of the plugins on the computer, without their signatures.
    fn programs(&self) -> Vec<String> {
        let mut found = Vec::new();
        let mut folders = vec![self.data().join("plugins")];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).into_iter().flatten() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_none_or(|kind| kind != "sig") {
                    found.push(path.file_stem().unwrap().to_str().unwrap().to_owned());
                }
            }
        }
        found.sort();
        found
    }

    /// Does something with the API over the data of the application.
    async fn with_api<T>(&self, act: impl AsyncFnOnce(Router) -> T) -> T {
        assert!(self.running.is_none(), "the application is open");
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("index.html"), "<!DOCTYPE html>").unwrap();
        let workspace = Workspace::new(self.data());
        let storage = workspace.open().await.unwrap();
        let answer = act(desktop_router(
            &storage,
            DeliveryWaker::new(),
            Programs::from_environment(&workspace.plugins()).unwrap(),
            workspace.github(),
            WebInterface::open(folder.path()).unwrap(),
        ))
        .await;
        storage.close().await;
        answer
    }
}

async fn ask(api: &Router, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header(CONTENT_TYPE, "application/json")
        .header(ORIGIN, DESKTOP_ORIGIN)
        .header(HOST, "localhost")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = api.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

fn list(ids: &str) -> Vec<&str> {
    ids.split(", ").collect()
}

#[given(expr = "un espacio de trabajo que usa los plugins {string}")]
async fn uses(world: &mut InstalledWorld, ids: String) {
    let organization = world
        .with_api(async |api| {
            let person = json!({"username": "lucia.m", "organization_name": "Taller Norte"});
            let (status, opened) = ask(&api, Method::POST, "/workspace", person).await;
            assert_eq!(status, StatusCode::CREATED, "{opened}");
            let organization = opened["organization_id"].as_str().unwrap().to_owned();
            let choice = json!({"use": "personal", "chosen": list(&ids), "revision": 0});
            let path = format!("/organizations/{organization}/plugins");
            let (status, answer) = ask(&api, Method::PUT, &path, choice).await;
            assert_eq!(status, StatusCode::OK, "{answer}");
            organization
        })
        .await;
    world.organization = organization;
    assert_eq!(world.programs(), Vec::<String>::new());
}

#[then(expr = "llegan al equipo los programas de {string}")]
fn arrive(world: &mut InstalledWorld, ids: String) {
    let mut expected: Vec<_> = list(&ids)
        .into_iter()
        .map(|id| format!("ceiba-plugin-{id}"))
        .collect();
    expected.sort();
    let start = Instant::now();
    while world.programs() != expected {
        assert!(
            start.elapsed() < PATIENCE,
            "there are only {:?}",
            world.programs()
        );
        thread::sleep(Duration::from_millis(200));
    }
}

#[then("en el equipo no hay programas de plugins")]
fn no_programs(world: &mut InstalledWorld) {
    assert_eq!(world.programs(), Vec::<String>::new());
}

#[when("un proyecto se conecta con un repositorio de GitHub")]
async fn connects(world: &mut InstalledWorld) {
    let organization = world.organization.clone();
    world
        .with_api(async |api| {
            let path = format!("/organizations/{organization}/projects");
            let project = json!({
                "name": "Tienda", "key": "TI", "template": "kanban", "language": "es",
            });
            let (status, project) = ask(&api, Method::POST, &path, project).await;
            assert_eq!(status, StatusCode::CREATED, "{project}");
            let project = project["project_id"].as_str().unwrap();
            let repository = json!({"name": "acme/tienda", "token": "token-de-prueba"});
            let path = format!("{path}/{project}/github");
            let (status, answer) = ask(&api, Method::POST, &path, repository).await;
            assert_eq!(status, StatusCode::CREATED, "{answer}");
        })
        .await;
    questions().lock().unwrap().clear();
}

/// The application asks by itself, a moment after opening (D74).
#[then("la aplicación pregunta a GitHub por ese repositorio")]
fn asks_github(_: &mut InstalledWorld) {
    let start = Instant::now();
    loop {
        let asked = questions().lock().unwrap().clone();
        if asked.iter().any(|question| question.contains("tienda")) {
            return;
        }
        assert!(start.elapsed() < PATIENCE, "it asked only {asked:?}");
        thread::sleep(Duration::from_millis(200));
    }
}

#[when("el espacio de trabajo deja de usar los plugins")]
async fn stops_using(world: &mut InstalledWorld) {
    let path = format!("/organizations/{}/plugins", world.organization);
    world
        .with_api(async |api| {
            let choice = json!({"use": "personal", "chosen": [], "revision": 1});
            let (status, answer) = ask(&api, Method::PUT, &path, choice).await;
            assert_eq!(status, StatusCode::OK, "{answer}");
        })
        .await;
}
