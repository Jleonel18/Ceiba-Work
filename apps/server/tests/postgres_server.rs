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
use std::path::{Path, PathBuf};
use std::time::Duration;

use ceiba_identity::application::ExpelMember;
use ceiba_identity::domain::{
    AccountId as IdentityAccountId, OrganizationId as IdentityOrganizationId,
};
use ceiba_issues::application::ports::{CreateOutcome, IssueRepository};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, Creation, Issue, IssueId, IssueType, NewIssue,
    OrganizationId as IssuesOrganizationId, ProjectId as IssuesProjectId,
    ProjectKey as IssuesProjectKey, Status as IssuesStatus, StatusId as IssuesStatusId,
};
use ceiba_kernel::{Id, Language, SystemClock, Timestamp, UuidV7Generator};
use ceiba_projects::application::ports::ProjectRepository;
use ceiba_projects::application::{CreateProject, CreateProjectCommand};
use ceiba_projects::domain::{
    AccountId, OrganizationId, Project, ProjectId, ProjectTemplate, Role,
};
use ceiba_security::RandomProjectCodeGenerator;
use ceiba_server::{
    BACKUP_DIR, DATABASE_URL, DeliveryWaker, INSECURE_COOKIES, IdentityOrganizationAccess,
    ServerConfig, config_from,
};
use ceiba_storage_sql::postgres::PostgresStorage;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::ProjectId as WorkflowProjectId;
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
        Self::start_with_backups(database, None).await
    }

    async fn start_with_backups(database: &TestDatabase, dir: Option<&Path>) -> Self {
        let config: ServerConfig = config_from(|name| match name {
            BACKUP_DIR => dir.map(|dir| dir.to_str().unwrap().to_owned()),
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
        self.json.as_ref().unwrap()["code"].as_str().unwrap()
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

/// Waits up to 5 seconds for `check` to hold, asking again every 50 ms.
async fn eventually<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    for _ in 0..100 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("gave up waiting for: {what}");
}

/// An organization with its owner `ana` (logged in) and a member `luis`,
/// who creates the project `LUIS` and so is its only admin. The project is
/// created with its use case over the same PostgreSQL, so these tests do not
/// depend on the API of projects (the one below does).
struct Team {
    owner_token: String,
    organization: OrganizationId,
    owner: AccountId,
    member: AccountId,
    project: Project,
}

async fn team_with_a_project(server: &RunningServer) -> Team {
    let founded = found(server).await;
    assert_eq!(founded.status, 201, "{founded:?}");
    let founded = founded.json.unwrap();
    let id = |field: &str| -> Id { founded[field].as_str().unwrap().parse().unwrap() };
    let organization = OrganizationId::new(id("organization_id"));
    let owner = AccountId::new(id("account_id"));
    let owner_token = log_in(server, PASSWORD).await.session_cookie();

    let code = server
        .request(
            "GET",
            &format!("/api/v1/organizations/{}/team-code", organization.as_id()),
            Some(&owner_token),
            None,
        )
        .await;
    assert_eq!(code.status, 200, "{code:?}");
    let registered = server
        .request(
            "POST",
            "/api/v1/accounts",
            None,
            Some(json!({
                "team_code": code.json.unwrap()["team_code"],
                "username": "luis",
                "email": "luis@example.com",
                "password": PASSWORD,
            })),
        )
        .await;
    assert_eq!(registered.status, 201, "{registered:?}");
    let member = AccountId::new(
        registered.json.unwrap()["account_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap(),
    );

    let storage = &server.storage;
    let access = IdentityOrganizationAccess::new(storage.accounts(), storage.organizations());
    let project = CreateProject::new(
        &storage.projects(),
        &access,
        &DeliveryWaker::new(),
        &SystemClock,
        &UuidV7Generator::new(SystemClock),
        &RandomProjectCodeGenerator,
    )
    .execute(
        member,
        organization,
        CreateProjectCommand {
            name: "Luis".to_owned(),
            key: "LUIS".to_owned(),
            template: ProjectTemplate::Scrum,
            language: Language::Spanish,
        },
    )
    .await
    .unwrap();
    Team {
        owner_token,
        organization,
        owner,
        member,
        project,
    }
}

impl Team {
    /// Waits until the member left the project and the owner, who was not
    /// in it, is its admin: the reaction of projects to the expulsion.
    async fn wait_for_the_member_to_be_removed(&self, storage: &PostgresStorage) {
        let projects = storage.projects();
        eventually("the expelled member to leave the project", || async {
            let member = projects
                .find_membership(self.project.id(), self.member)
                .await
                .unwrap();
            let owner = projects
                .find_membership(self.project.id(), self.owner)
                .await
                .unwrap();
            member.is_none() && owner.is_some_and(|owner| owner.role() == Role::Admin)
        })
        .await;
    }
}

/// An expulsion made through the API reaches projects without anyone
/// calling the reaction: the server delivers the stored event.
#[tokio::test(flavor = "multi_thread")]
async fn an_expelled_member_leaves_the_projects_and_the_owner_takes_them_over() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let team = team_with_a_project(&server).await;
    assert!(
        server
            .storage
            .projects()
            .find_membership(team.project.id(), team.member)
            .await
            .unwrap()
            .is_some_and(|membership| membership.role() == Role::Admin)
    );

    let expelled = server
        .request(
            "POST",
            &format!(
                "/api/v1/organizations/{}/members/luis/expulsion",
                team.organization.as_id()
            ),
            Some(&team.owner_token),
            None,
        )
        .await;
    assert_eq!(expelled.status, 204, "{expelled:?}");

    team.wait_for_the_member_to_be_removed(&server.storage)
        .await;
    server.stop().await;
    database.drop().await;
}

/// What the copy of the writers of issues knows of the account in the
/// project (D46), if anything.
async fn copy_of_writers(database: &TestDatabase, project: Id, account: Id) -> Option<bool> {
    let pool = PgPool::connect(&database.url).await.unwrap();
    let may_write = sqlx::query_scalar(
        "SELECT may_write FROM issue_writer
         WHERE project_id = $1::uuid AND account_id = $2::uuid",
    )
    .bind(project.to_string())
    .bind(account.to_string())
    .fetch_optional(&pool)
    .await
    .unwrap();
    pool.close().await;
    may_write
}

/// The expulsion reaches the copy of the writers of issues through the
/// events of projects, without anyone calling the reaction (D46): the
/// expelled member is known not to write, and the owner who took the
/// project over is known to.
#[tokio::test(flavor = "multi_thread")]
async fn an_expelled_member_stops_writing_issues_in_the_copy_of_issues() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let team = team_with_a_project(&server).await;
    let project = team.project.id().as_id();
    let (member, owner) = (team.member.as_id(), team.owner.as_id());
    eventually("the creator to be a writer in the copy", || async {
        copy_of_writers(&database, project, member).await == Some(true)
    })
    .await;

    let expelled = server
        .request(
            "POST",
            &format!(
                "/api/v1/organizations/{}/members/luis/expulsion",
                team.organization.as_id()
            ),
            Some(&team.owner_token),
            None,
        )
        .await;
    assert_eq!(expelled.status, 204, "{expelled:?}");

    eventually("the copy to know the member may not write", || async {
        copy_of_writers(&database, project, member).await == Some(false)
    })
    .await;
    eventually("the copy to know the owner may write", || async {
        copy_of_writers(&database, project, owner).await == Some(true)
    })
    .await;
    server.stop().await;
    database.drop().await;
}

/// What was stored while no server ran is delivered when one starts (D29):
/// the log is the guarantee, not the wake-up.
#[tokio::test(flavor = "multi_thread")]
async fn events_stored_before_the_server_started_are_delivered_at_startup() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let team = team_with_a_project(&server).await;
    server.stop().await;

    // No server, no delivery: the expulsion is only stored.
    let storage = PostgresStorage::connect(&database.url).await.unwrap();
    ExpelMember::new(
        &storage.accounts(),
        &storage.organizations(),
        &DeliveryWaker::new(),
        &SystemClock,
        &UuidV7Generator::new(SystemClock),
    )
    .execute(
        IdentityAccountId::new(team.owner.as_id()),
        IdentityOrganizationId::new(team.organization.as_id()),
        "luis",
    )
    .await
    .unwrap();
    let still_a_member = storage
        .projects()
        .find_membership(team.project.id(), team.member)
        .await
        .unwrap();
    assert!(still_a_member.is_some());

    let server = RunningServer::start(&database).await;
    team.wait_for_the_member_to_be_removed(&server.storage)
        .await;
    server.stop().await;
    storage.close().await;
    database.drop().await;
}

/// Registers `username` with the team code and logs them in: the token of
/// their session.
async fn join_and_log_in(
    server: &RunningServer,
    team_code: &Value,
    username: &str,
) -> (String, Id) {
    let registered = server
        .request(
            "POST",
            "/api/v1/accounts",
            None,
            Some(json!({
                "team_code": team_code,
                "username": username,
                "email": format!("{username}@example.com"),
                "password": PASSWORD,
            })),
        )
        .await;
    assert_eq!(registered.status, 201, "{registered:?}");
    let account_id = registered.json.unwrap()["account_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let logged_in = server
        .request(
            "POST",
            "/api/v1/sessions",
            None,
            Some(json!({ "username": username, "password": PASSWORD, "device": username })),
        )
        .await;
    assert_eq!(logged_in.status, 201, "{logged_in:?}");
    (logged_in.session_cookie(), account_id)
}

/// The API of projects over the real server and PostgreSQL (D30): create a
/// project, add a member, list the members and open it; then an expulsion
/// made through the API closes the project to the member at once and, once
/// the stored event is delivered, removes their membership.
#[tokio::test(flavor = "multi_thread")]
async fn a_project_is_created_shared_and_closed_to_an_expelled_member_through_the_api() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let founded = found(&server).await;
    assert_eq!(founded.status, 201, "{founded:?}");
    let organization = founded.json.unwrap()["organization_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let owner_token = log_in(&server, PASSWORD).await.session_cookie();
    let projects = format!("/api/v1/organizations/{organization}/projects");
    let code = server
        .request(
            "GET",
            &format!("/api/v1/organizations/{organization}/team-code"),
            Some(&owner_token),
            None,
        )
        .await;
    let team_code = code.json.unwrap()["team_code"].clone();
    let (luis_token, luis) = join_and_log_in(&server, &team_code, "luis").await;
    let (sara_token, sara) = join_and_log_in(&server, &team_code, "sara").await;

    let created = server
        .request(
            "POST",
            &projects,
            Some(&luis_token),
            Some(json!({ "name": "Aplicación móvil", "key": "APP", "template": "scrum" })),
        )
        .await;
    assert_eq!(created.status, 201, "{created:?}");
    let created = created.json.unwrap();
    assert_eq!(created["key"], "APP");
    let project = format!("{projects}/{}", created["project_id"].as_str().unwrap());

    let added = server
        .request(
            "POST",
            &format!("{project}/members"),
            Some(&luis_token),
            Some(json!({ "account_id": sara.to_string(), "role": "member" })),
        )
        .await;
    assert_eq!(added.status, 201, "{added:?}");

    let members = server
        .request(
            "GET",
            &format!("{project}/members"),
            Some(&luis_token),
            None,
        )
        .await;
    assert_eq!(members.status, 200, "{members:?}");
    assert_eq!(members.headers["cache-control"], "no-store");
    let mut seen: Vec<(String, String)> = members.json.unwrap()["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| {
            (
                member["account_id"].as_str().unwrap().to_owned(),
                member["role"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    seen.sort();
    let mut expected = vec![
        (luis.to_string(), "admin".to_owned()),
        (sara.to_string(), "member".to_owned()),
    ];
    expected.sort();
    assert_eq!(seen, expected);

    let opened = server
        .request("GET", &project, Some(&sara_token), None)
        .await;
    assert_eq!(opened.status, 200, "{opened:?}");
    let opened = opened.json.unwrap();
    assert_eq!(opened["key"], "APP");
    assert_eq!(opened["name"], "Aplicación móvil");
    assert_eq!(opened["template"], "scrum");
    assert_eq!(opened["role"], "member");

    let expelled = server
        .request(
            "POST",
            &format!("/api/v1/organizations/{organization}/members/sara/expulsion"),
            Some(&owner_token),
            None,
        )
        .await;
    assert_eq!(expelled.status, 204, "{expelled:?}");

    // At once, whether or not the stored event was delivered yet.
    let refused = server
        .request("GET", &project, Some(&sara_token), None)
        .await;
    assert_eq!(refused.status, 403, "{refused:?}");
    assert_eq!(refused.error_code(), "not_allowed");

    // After the delivery, her membership is gone from the members list.
    eventually("the expelled member to leave the project", || async {
        let members = server
            .request(
                "GET",
                &format!("{project}/members"),
                Some(&luis_token),
                None,
            )
            .await;
        members.status == 200
            && members.json.unwrap()["members"]
                .as_array()
                .is_some_and(|members| {
                    members.len() == 1 && members[0]["account_id"] == luis.to_string()
                })
    })
    .await;
    // The list hides memberships that no longer count even before the
    // cleanup; the stored one disappears when the event is delivered (D25).
    let project_id = ProjectId::new(created["project_id"].as_str().unwrap().parse().unwrap());
    let repository = server.storage.projects();
    eventually("the stored membership to be removed", || async {
        repository
            .find_membership(project_id, AccountId::new(sara))
            .await
            .unwrap()
            .is_none()
    })
    .await;

    server.stop().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_project_gets_its_workflow_in_the_language_it_was_created_in() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let founded = found(&server).await;
    assert_eq!(founded.status, 201, "{founded:?}");
    let organization = founded.json.unwrap()["organization_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let owner_token = log_in(&server, PASSWORD).await.session_cookie();

    let created = server
        .request(
            "POST",
            &format!("/api/v1/organizations/{organization}/projects"),
            Some(&owner_token),
            Some(json!({
                "name": "Web",
                "key": "WEB",
                "template": "scrum",
                "language": "en",
            })),
        )
        .await;
    assert_eq!(created.status, 201, "{created:?}");
    let project = WorkflowProjectId::new(
        created.json.unwrap()["project_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap(),
    );

    // The reaction of workflow to `ProjectCreated`, delivered from the log
    // by the server (D29, D37).
    let workflows = server.storage.workflows();
    eventually("the workflow of the new project to be prepared", || async {
        workflows.find(project).await.unwrap().is_some()
    })
    .await;
    let workflow = workflows.find(project).await.unwrap().unwrap();
    let names: Vec<&str> = workflow
        .statuses()
        .iter()
        .map(|status| status.name().as_str())
        .collect();
    assert_eq!(names, ["To do", "In progress", "Done"]);

    // The same workflow through the API (D38).
    let shown = server
        .request(
            "GET",
            &format!(
                "/api/v1/organizations/{organization}/projects/{}/workflow",
                project.as_id()
            ),
            Some(&owner_token),
            None,
        )
        .await;
    assert_eq!(shown.status, 200, "{shown:?}");
    let shown = shown.json.unwrap();
    let names: Vec<&str> = shown["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|status| status["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["To do", "In progress", "Done"]);
    assert_eq!(shown["board"]["mode"], "sprint");

    server.stop().await;
    database.drop().await;
}

/// A founded organization with one project whose workflow is prepared, and
/// a status "Review" added to it through the API: what the tests of
/// removing statuses start from (D42).
struct ProjectWithReview {
    organization: String,
    project: WorkflowProjectId,
    owner_token: String,
    review: String,
}

impl ProjectWithReview {
    async fn create(server: &RunningServer) -> Self {
        let founded = found(server).await;
        assert_eq!(founded.status, 201, "{founded:?}");
        let organization = founded.json.unwrap()["organization_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let owner_token = log_in(server, PASSWORD).await.session_cookie();
        let created = server
            .request(
                "POST",
                &format!("/api/v1/organizations/{organization}/projects"),
                Some(&owner_token),
                Some(json!({ "name": "Web", "key": "WEB", "template": "scrum" })),
            )
            .await;
        assert_eq!(created.status, 201, "{created:?}");
        let project = WorkflowProjectId::new(
            created.json.unwrap()["project_id"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap(),
        );
        let workflows = server.storage.workflows();
        eventually("the workflow of the new project to be prepared", || async {
            workflows.find(project).await.unwrap().is_some()
        })
        .await;
        let added = server
            .request(
                "POST",
                &format!(
                    "/api/v1/organizations/{organization}/projects/{}/workflow/statuses",
                    project.as_id()
                ),
                Some(&owner_token),
                Some(json!({ "name": "Review", "category": "in_progress" })),
            )
            .await;
        assert_eq!(added.status, 201, "{added:?}");
        let review = added.json.unwrap()["statuses"]
            .as_array()
            .unwrap()
            .iter()
            .find(|status| status["name"] == "Review")
            .unwrap()["status_id"]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            organization,
            project,
            owner_token,
            review,
        }
    }

    async fn remove_review(&self, server: &RunningServer) -> Answer {
        server
            .request(
                "DELETE",
                &format!(
                    "/api/v1/organizations/{}/projects/{}/workflow/statuses/{}",
                    self.organization,
                    self.project.as_id(),
                    self.review
                ),
                Some(&self.owner_token),
                None,
            )
            .await
    }

    fn issues_place(&self) -> (IssuesProjectId, IssuesStatusId) {
        (
            IssuesProjectId::new(self.project.as_id()),
            IssuesStatusId::new(self.review.parse().unwrap()),
        )
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_status_with_issues_is_not_removed() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let place = ProjectWithReview::create(&server).await;
    // The API of issues comes with part 3 of E4-1: the issue is stored
    // straight in the PostgreSQL repository the server uses.
    let (project, status) = place.issues_place();
    let now = Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap();
    let draft = Issue::create(
        NewIssue {
            id: IssueId::new(Id::new_v7(now)),
            project_id: project,
            organization_id: IssuesOrganizationId::new(place.organization.parse().unwrap()),
            project_key: &IssuesProjectKey::new("WEB"),
            issue_type: IssueType::Task,
            title: "Publish the app",
            description: None,
            parent: None,
            status: &IssuesStatus {
                id: status,
                name: "Review".to_owned(),
            },
        },
        Creation {
            event_id: Id::new_v7(now),
            actor: IssuesAccountId::new(Id::new_v7(now)),
            now,
        },
    )
    .unwrap();
    let stored = server.storage.issues().create(draft, &[]).await.unwrap();
    assert!(matches!(stored, CreateOutcome::Created(_)));

    let removed = place.remove_review(&server).await;
    assert_eq!(removed.status, 409, "{removed:?}");
    assert_eq!(removed.error_code(), "status_has_issues");
    let workflow = server
        .storage
        .workflows()
        .find(place.project)
        .await
        .unwrap()
        .unwrap();
    assert!(
        workflow
            .statuses()
            .iter()
            .any(|status| status.name().as_str() == "Review")
    );

    server.stop().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_status_is_retired_before_it_leaves_the_workflow() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let place = ProjectWithReview::create(&server).await;

    let removed = place.remove_review(&server).await;
    assert_eq!(removed.status, 200, "{removed:?}");

    // Issues decided «retired» before the status left the workflow (D42):
    // no issue goes into it, without waiting for any delivery.
    let (project, status) = place.issues_place();
    let decision = server
        .storage
        .issues()
        .find_retirement(project, status)
        .await
        .unwrap()
        .expect("a decision about the removed status");
    assert!(!decision.admits_issues(), "{decision:?}");

    server.stop().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_server_ends_a_removal_left_halfway() {
    use ceiba_workflow::domain::{AccountId as WorkflowAccountId, Change, StatusId};
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let place = ProjectWithReview::create(&server).await;
    // The process that removed «Review» stopped right after marking it: the
    // first step, with its `StatusRetiring` in the log (D42).
    let workflows = server.storage.workflows();
    let mut workflow = workflows.find(place.project).await.unwrap().unwrap();
    let now = Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap();
    let retiring = workflow
        .begin_removal(
            StatusId::new(place.review.parse().unwrap()),
            Change {
                event_id: Id::new_v7(now),
                actor: WorkflowAccountId::new(Id::new_v7(now)),
                now,
            },
        )
        .unwrap();
    workflows.save(&workflow, &[retiring]).await.unwrap();

    // The delivery of the server hands it to `workflow.status-retirement`,
    // which ends it.
    eventually("the removal to end", || async {
        workflows
            .find(place.project)
            .await
            .unwrap()
            .unwrap()
            .statuses()
            .iter()
            .all(|status| status.name().as_str() != "Review")
    })
    .await;

    server.stop().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issues_are_created_and_listed_through_the_api() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let server = RunningServer::start(&database).await;
    let place = ProjectWithReview::create(&server).await;
    let issues = format!(
        "/api/v1/organizations/{}/projects/{}/issues",
        place.organization,
        place.project.as_id()
    );

    let epic = server
        .request(
            "POST",
            &issues,
            Some(&place.owner_token),
            Some(serde_json::json!({ "type": "epic", "title": "Access" })),
        )
        .await;
    assert_eq!(epic.status, 201, "{epic:?}");
    let epic = epic.json.unwrap();
    assert_eq!(epic["key"], "WEB-1");
    let story = server
        .request(
            "POST",
            &issues,
            Some(&place.owner_token),
            Some(serde_json::json!({
                "type": "story",
                "title": "Sign in",
                "description": "With **email**",
                "parent_id": epic["issue_id"],
            })),
        )
        .await;
    assert_eq!(story.status, 201, "{story:?}");

    let listed = server
        .request("GET", &issues, Some(&place.owner_token), None)
        .await;
    assert_eq!(listed.status, 200, "{listed:?}");
    let listed = listed.json.unwrap();
    let keys: Vec<&str> = listed["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| issue["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["WEB-1", "WEB-2"]);
    assert_eq!(listed["issues"][1]["parent_id"], epic["issue_id"]);
    assert_eq!(listed["issues"][1]["description"], "With **email**");

    server.stop().await;
    database.drop().await;
}

/// The daily backup is made as soon as the server starts without one, and
/// restored into an empty database it gives a server where people log in
/// with what they had (E13-4). Restarting the server makes no more.
#[tokio::test(flavor = "multi_thread")]
async fn the_daily_backup_gives_the_server_back() {
    let (Some(database), Some(fresh)) =
        (TestDatabase::create().await, TestDatabase::create().await)
    else {
        return;
    };
    let server = RunningServer::start(&database).await;
    assert_eq!(found(&server).await.status, 201);
    server.stop().await;

    let dir = tempfile::tempdir().unwrap();
    let backups = || -> Vec<PathBuf> {
        std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "gz"))
            .collect()
    };
    let server = RunningServer::start_with_backups(&database, Some(dir.path())).await;
    eventually("the daily backup", || async { backups().len() == 1 }).await;
    server.stop().await;
    let server = RunningServer::start_with_backups(&database, Some(dir.path())).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    server.stop().await;
    let backup = backups();
    assert_eq!(backup.len(), 1, "{backup:?}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&backup[0]).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let config =
        |url: &str| config_from(|name| (name == DATABASE_URL).then(|| url.to_owned())).unwrap();
    // By hand: to a new file, never over one that exists.
    let file = dir.path().join("by-hand.gz");
    let by_hand = config(&database.url);
    ceiba_server::back_up(&by_hand, Some(file.clone()))
        .await
        .unwrap();
    assert!(ceiba_server::back_up(&by_hand, Some(file)).await.is_err());
    assert!(ceiba_server::back_up(&by_hand, None).await.is_err());

    let restored = config(&fresh.url);
    ceiba_server::restore(&restored, &backup[0]).await.unwrap();
    assert!(ceiba_server::restore(&restored, &backup[0]).await.is_err());
    let server = RunningServer::start(&fresh).await;
    let logged_in = log_in(&server, PASSWORD).await;
    assert_eq!(logged_in.status, 201, "{logged_in:?}");
    server.stop().await;
    database.drop().await;
    fresh.drop().await;
}
