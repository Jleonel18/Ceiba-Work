//! The whole server against a real PostgreSQL: the real router served on a
//! real socket, the PostgreSQL repositories, Argon2id through
//! `YieldingPasswordHasher` and graceful shutdown.
//!
//! These tests need a PostgreSQL server. Start the one of the repository
//! with `docker compose up -d` and point the tests at it:
//!
//! ```text
//! CEIBA_TEST_POSTGRES_URL=postgres://ceiba:ceiba@localhost:54329/postgres
//! ```
//!
//! Without that variable every test here is skipped with a notice. Each test
//! runs in its own database, created for it and dropped at the end.
//!
//! The runtime is multi-threaded, as the binary's: Argon2id runs inside
//! `block_in_place`, which a current-thread runtime does not allow.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::net::SocketAddr;

use ceiba_kernel::{Id, Timestamp};
use ceiba_server::{DATABASE_URL, INSECURE_COOKIES, ServerConfig, config_from};
use ceiba_storage_sql::postgres::PostgresStorage;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

const URL_VARIABLE: &str = "CEIBA_TEST_POSTGRES_URL";

/// A database of its own for one test.
struct TestDatabase {
    admin: PgPool,
    name: String,
    url: String,
}

impl TestDatabase {
    /// `None` when no PostgreSQL server was configured for the tests.
    async fn create() -> Option<Self> {
        let Ok(admin_url) = std::env::var(URL_VARIABLE) else {
            eprintln!("skipped: set {URL_VARIABLE} to run the PostgreSQL tests");
            return None;
        };
        let admin = PgPool::connect(&admin_url).await.unwrap();
        // The name is generated here, never taken from outside.
        let unique = Id::new_v7(Timestamp::UNIX_EPOCH)
            .to_string()
            .replace('-', "");
        let name = format!("ceiba_server_test_{unique}");
        sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .unwrap();
        let (server, _database) = admin_url.rsplit_once('/').unwrap();
        let url = format!("{server}/{name}");
        Some(Self { admin, name, url })
    }

    async fn drop(self) {
        sqlx::query(AssertSqlSafe(format!("DROP DATABASE {}", self.name)))
            .execute(&self.admin)
            .await
            .unwrap();
    }
}

/// The server, running on a free port of this machine.
struct RunningServer {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    serving: JoinHandle<std::io::Result<()>>,
    storage: PostgresStorage,
}

impl RunningServer {
    async fn start(database: &TestDatabase) -> Self {
        let config: ServerConfig = config_from(|name| match name {
            DATABASE_URL => Some(database.url.clone()),
            // Plain HTTP in the test, as in development.
            INSECURE_COOKIES => Some("1".to_owned()),
            _ => None,
        })
        .unwrap();
        let storage = PostgresStorage::connect(config.database_url.expose())
            .await
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let serving = tokio::spawn({
            let storage = storage.clone();
            async move {
                ceiba_server::serve(listener, &storage, &config, async {
                    let _ = stopped.await;
                })
                .await
            }
        });
        Self {
            address,
            stop,
            serving,
            storage,
        }
    }

    /// Stops it gracefully and checks it stopped without an error.
    async fn stop(self) {
        self.stop.send(()).unwrap();
        self.serving.await.unwrap().unwrap();
        self.storage.close().await;
    }

    /// One request over its own connection, in plain HTTP/1.1.
    async fn request(
        &self,
        method: &str,
        path: &str,
        cookie: Option<&str>,
        body: Option<Value>,
    ) -> Answer {
        let body = body.map(|body| body.to_string()).unwrap_or_default();
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\
             Content-Length: {}\r\n",
            self.address,
            body.len()
        );
        if !body.is_empty() {
            head.push_str("Content-Type: application/json\r\n");
        }
        if let Some(cookie) = cookie {
            head.push_str(&format!("Cookie: ceiba_session={cookie}\r\n"));
        }
        head.push_str("\r\n");

        let mut stream = TcpStream::connect(self.address).await.unwrap();
        stream.write_all(head.as_bytes()).await.unwrap();
        stream.write_all(body.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        Answer::parse(&String::from_utf8(raw).unwrap())
    }
}

/// What the server answered to one request.
#[derive(Debug)]
struct Answer {
    status: u16,
    /// Lowercase names; a repeated header keeps its last value.
    headers: HashMap<String, String>,
    /// Every `Set-Cookie`, in order: a login sets two (session and device).
    set_cookies: Vec<String>,
    json: Option<Value>,
}

impl Answer {
    fn parse(raw: &str) -> Self {
        let (head, body) = raw.split_once("\r\n\r\n").unwrap();
        let mut lines = head.split("\r\n");
        let status = lines.next().unwrap().split(' ').nth(1).unwrap();
        let pairs: Vec<(String, String)> = lines
            .map(|line| {
                let (name, value) = line.split_once(':').unwrap();
                (name.trim().to_ascii_lowercase(), value.trim().to_owned())
            })
            .collect();
        let set_cookies = pairs
            .iter()
            .filter(|(name, _)| name == "set-cookie")
            .map(|(_, value)| value.clone())
            .collect();
        Self {
            status: status.parse().unwrap(),
            headers: pairs.into_iter().collect(),
            set_cookies,
            json: serde_json::from_str(body).ok(),
        }
    }

    fn error_code(&self) -> &str {
        self.json.as_ref().unwrap()["error"]["code"]
            .as_str()
            .unwrap()
    }

    /// The whole `Set-Cookie` of the cookie `name`.
    fn set_cookie(&self, name: &str) -> &str {
        let prefix = format!("{name}=");
        self.set_cookies
            .iter()
            .find(|cookie| cookie.starts_with(&prefix))
            .unwrap_or_else(|| panic!("no {name} cookie in {:?}", self.set_cookies))
    }

    /// The value of the cookie `name` the server set.
    fn cookie_value(&self, name: &str) -> String {
        let (pair, _attributes) = self.set_cookie(name).split_once(';').unwrap();
        pair.split_once('=').unwrap().1.to_owned()
    }

    /// The token of the session cookie the server set.
    fn session_cookie(&self) -> String {
        self.cookie_value("ceiba_session")
    }
}

const PASSWORD: &str = "Clave-de-Prueba-1";

async fn found(server: &RunningServer) -> Answer {
    server
        .request(
            "POST",
            "/api/v1/organizations",
            None,
            Some(json!({
                "username": "ana",
                "email": "ana@example.com",
                "password": PASSWORD,
                "organization_name": "Ceiba",
            })),
        )
        .await
}

async fn log_in(server: &RunningServer, password: &str) -> Answer {
    server
        .request(
            "POST",
            "/api/v1/sessions",
            None,
            Some(json!({ "username": "ana", "password": password, "device": "test" })),
        )
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_owner_founds_logs_in_and_sees_their_organization() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;

    let founded = found(&server).await;
    assert_eq!(founded.status, 201, "{founded:?}");
    let organization_id = founded.json.as_ref().unwrap()["organization_id"].clone();

    let logged_in = log_in(&server, PASSWORD).await;
    assert_eq!(logged_in.status, 201, "{logged_in:?}");
    let set_cookie = logged_in.set_cookie("ceiba_session");
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    assert!(!set_cookie.contains("Secure"), "{set_cookie}");
    // The first login from this client makes it a known device, stored in
    // PostgreSQL (E1-11).
    let device = logged_in.set_cookie("ceiba_device");
    assert!(device.contains("Path=/api/v1;"), "{device}");
    assert!(device.contains("HttpOnly"), "{device}");
    let token = logged_in.session_cookie();

    let me = server
        .request("GET", "/api/v1/me", Some(&token), None)
        .await;
    assert_eq!(me.status, 200, "{me:?}");
    let me = me.json.unwrap();
    assert_eq!(me["username"], "ana");
    assert_eq!(me["email"], "ana@example.com");
    assert_eq!(me["organizations"].as_array().unwrap().len(), 1);
    let organization = &me["organizations"][0];
    assert_eq!(organization["id"], organization_id);
    assert_eq!(organization["name"], "Ceiba");
    assert_eq!(organization["role"], "owner");
    assert_eq!(organization["expelled"], false);

    // The server already has its organization: founding again is refused.
    let again = found(&server).await;
    assert_eq!(again.status, 403);
    assert_eq!(again.error_code(), "registration_closed");

    server.stop().await;
    database.drop().await;
}

/// The limit per account is kept by the PostgreSQL login-attempt
/// repository: after 5 failures even the right password waits.
#[tokio::test(flavor = "multi_thread")]
async fn five_wrong_passwords_make_even_the_right_one_wait() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    assert_eq!(found(&server).await.status, 201);

    for _ in 0..5 {
        let wrong = log_in(&server, "Otra-Clave-1").await;
        assert_eq!(wrong.status, 401, "{wrong:?}");
    }
    let right = log_in(&server, PASSWORD).await;
    assert_eq!(right.status, 429, "{right:?}");
    assert_eq!(right.error_code(), "too_many_attempts");
    let retry_after: u64 = right.headers["retry-after"].parse().unwrap();
    assert!((1..=60).contains(&retry_after), "{retry_after}");

    server.stop().await;
    database.drop().await;
}

/// Two requests close the current session at the same time: both are
/// answered 204, and the session no longer works.
#[tokio::test(flavor = "multi_thread")]
async fn closing_the_current_session_twice_at_once_answers_both() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    assert_eq!(found(&server).await.status, 201);
    let token = log_in(&server, PASSWORD).await.session_cookie();

    let (first, second) = tokio::join!(
        server.request("DELETE", "/api/v1/sessions/current", Some(&token), None),
        server.request("DELETE", "/api/v1/sessions/current", Some(&token), None),
    );
    assert_eq!(first.status, 204, "{first:?}");
    assert_eq!(second.status, 204, "{second:?}");

    let me = server
        .request("GET", "/api/v1/me", Some(&token), None)
        .await;
    assert_eq!(me.status, 401, "{me:?}");

    server.stop().await;
    database.drop().await;
}
