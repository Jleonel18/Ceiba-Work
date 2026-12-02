//! The connection to PostgreSQL over TLS (D60): the server takes it from the
//! URL of `CEIBA_DATABASE_URL`, with libpq's `sslmode` and `sslrootcert`.
//!
//! These tests need the PostgreSQL with TLS of the repository, whose
//! certificate is for `localhost`, signed by a test CA:
//!
//! ```text
//! sh crates/adapters/storage-sql/tests/postgres-tls-certs.sh
//! docker compose --profile tls up -d --wait
//! CEIBA_TEST_POSTGRES_TLS_URL=postgres://ceiba:ceiba@localhost:54330/postgres
//! ```
//!
//! The variable has no `sslmode`: each test adds the one it checks. The CA is
//! read from `target/postgres-tls/ca.crt` at the root of the repository. The
//! test that a server without TLS is refused also uses the server of
//! `CEIBA_TEST_POSTGRES_URL`. Without the variables, the tests are skipped
//! with a notice.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use ceiba_identity::application::ports::StorageError;
use ceiba_kernel::{Id, Timestamp};
use ceiba_storage_sql::postgres::PostgresStorage;
use sqlx::{AssertSqlSafe, PgPool};

const TLS_URL_VARIABLE: &str = "CEIBA_TEST_POSTGRES_TLS_URL";
const PLAIN_URL_VARIABLE: &str = "CEIBA_TEST_POSTGRES_URL";

/// The test CA that signed the server's certificate.
fn test_ca() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let ca = root.join("target/postgres-tls/ca.crt");
    assert!(
        ca.is_file(),
        "{} is missing: run tests/postgres-tls-certs.sh first",
        ca.display()
    );
    ca.canonicalize().unwrap().display().to_string()
}

fn variable(name: &str) -> Option<String> {
    let value = std::env::var(name).ok();
    if value.is_none() {
        eprintln!("skipped: set {name} to run the PostgreSQL TLS tests");
    }
    value
}

/// The URL with `sslmode=verify-full` and the test CA, as a deployment
/// that checks the server's certificate writes it.
fn verified(url: &str) -> String {
    format!("{url}?sslmode=verify-full&sslrootcert={}", test_ca())
}

/// The URL of a new database on the same server.
fn with_database(url: &str, database: &str) -> String {
    let (server, _) = url.rsplit_once('/').unwrap();
    format!("{server}/{database}")
}

#[tokio::test]
async fn the_storage_works_over_tls_that_checks_the_server() {
    let Some(url) = variable(TLS_URL_VARIABLE) else {
        return;
    };
    let admin = PgPool::connect(&verified(&url)).await.unwrap();
    // The name is generated here, never taken from outside.
    let unique = Id::new_v7(Timestamp::UNIX_EPOCH)
        .to_string()
        .replace('-', "");
    let database = format!("ceiba_tls_{unique}");
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {database}")))
        .execute(&admin)
        .await
        .unwrap();
    let database_url = verified(&with_database(&url, &database));

    // Connecting applies the migrations, over TLS.
    let storage = PostgresStorage::connect(&database_url).await.unwrap();
    let pool = PgPool::connect(&database_url).await.unwrap();
    let (ssl, version): (bool, String) =
        sqlx::query_as("SELECT ssl, version FROM pg_stat_ssl WHERE pid = pg_backend_pid()")
            .fetch_one(&pool)
            .await
            .unwrap();
    pool.close().await;
    drop(storage);
    sqlx::query(AssertSqlSafe(format!(
        "DROP DATABASE {database} WITH (FORCE)"
    )))
    .execute(&admin)
    .await
    .unwrap();

    assert!(ssl, "the connection is not encrypted");
    assert!(version.starts_with("TLSv1."), "{version}");
}

/// Why connecting was refused; it must have been.
fn refusal(connected: Result<PostgresStorage, StorageError>) -> String {
    match connected {
        Ok(_) => panic!("connected, and it had to be refused"),
        Err(error) => error.message,
    }
}

#[tokio::test]
async fn a_certificate_for_another_host_is_refused() {
    let Some(url) = variable(TLS_URL_VARIABLE) else {
        return;
    };
    // The certificate is for `localhost`, not for this address of the same
    // server.
    assert!(
        url.contains("@localhost:"),
        "{TLS_URL_VARIABLE} must use localhost"
    );
    let other_host = verified(&url.replace("@localhost:", "@127.0.0.1:"));

    let refused = refusal(PostgresStorage::connect(&other_host).await);

    assert!(
        refused.contains("certificate not valid for name"),
        "{refused}"
    );
}

#[tokio::test]
async fn a_certificate_of_an_unknown_authority_is_refused() {
    let Some(url) = variable(TLS_URL_VARIABLE) else {
        return;
    };
    // Without `sslrootcert`, only the roots the server carries are trusted,
    // and the test CA is none of them.
    let unknown_authority = format!("{url}?sslmode=verify-full");

    let refused = refusal(PostgresStorage::connect(&unknown_authority).await);

    assert!(refused.contains("UnknownIssuer"), "{refused}");
}

#[tokio::test]
async fn a_server_without_tls_is_refused_when_tls_is_required() {
    let Some(url) = variable(PLAIN_URL_VARIABLE) else {
        return;
    };

    let refused = refusal(PostgresStorage::connect(&format!("{url}?sslmode=require")).await);

    assert!(refused.contains("does not support TLS"), "{refused}");
}
