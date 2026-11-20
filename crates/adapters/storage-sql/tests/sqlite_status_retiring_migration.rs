//! The migration `0020_status_retiring` turns the marks of D41 into the
//! decisions of D42 on SQLite: a removed status stays retired, also when its
//! `StatusRemoved` was never delivered, and a reservation of a status still
//! in the workflow goes, so issues go into it again.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_issues::application::ports::IssueRepository;
use ceiba_issues::domain::{
    ProjectId as IssuesProjectId, RetirementDecision, RetirementMark, StatusId as IssuesStatusId,
};
use ceiba_kernel::Id;
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_workflow::application::ports::WorkflowRepository;
use ceiba_workflow::domain::ProjectId;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;

const BEFORE_RETIRING: i64 = 19;
const AT: &str = "2026-11-20T10:00:00.000Z";

fn new_id() -> Id {
    Id::new_v7(ceiba_kernel::Timestamp::parse_rfc3339(AT).unwrap())
}

async fn mark(pool: &SqlitePool, project: Id, status: Id, reserved: bool, retired: bool) {
    sqlx::query(
        "INSERT INTO status_retirement
             (project_id, status_id, reservation_id, reserved_until, stale_before, retired)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(project.to_string())
    .bind(status.to_string())
    .bind(reserved.then(|| new_id().to_string()))
    .bind(reserved.then_some("2026-11-20T10:01:00.000Z"))
    .bind(Some(AT))
    .bind(retired)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_marks_of_d41_become_decisions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    sqlx::migrate!("migrations/sqlite")
        .run_to(BEFORE_RETIRING, &pool)
        .await
        .unwrap();
    // A workflow with three statuses: «Por hacer», «En curso» and «Hecho».
    let project = new_id();
    let (to_do, doing, done) = (new_id(), new_id(), new_id());
    sqlx::query(
        "INSERT INTO workflow
             (project_id, organization_id, default_done, board_mode, revision, created_at,
              updated_at)
         VALUES (?1, ?2, ?3, 'sprint', 4, ?4, ?4)",
    )
    .bind(project.to_string())
    .bind(new_id().to_string())
    .bind(done.to_string())
    .bind(AT)
    .execute(&pool)
    .await
    .unwrap();
    for (position, (id, name, category)) in [
        (to_do, "Por hacer", "to_do"),
        (doing, "En curso", "in_progress"),
        (done, "Hecho", "done"),
    ]
    .into_iter()
    .enumerate()
    {
        sqlx::query(
            "INSERT INTO status (id, project_id, name, category, position)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(id.to_string())
        .bind(project.to_string())
        .bind(name)
        .bind(category)
        .bind(i64::try_from(position).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    }
    // Removed for good; removed with its StatusRemoved still pending; and a
    // reservation, and a released one, of statuses still in the workflow.
    let (removed, pending) = (new_id(), new_id());
    mark(&pool, project, removed, false, true).await;
    mark(&pool, project, pending, true, false).await;
    mark(&pool, project, to_do, true, false).await;
    mark(&pool, project, doing, false, false).await;
    pool.close().await;

    let storage = SqliteStorage::open(&path).await.unwrap();
    let issues = storage.issues();
    let decision = |status: Id| {
        let issues = issues.clone();
        async move {
            issues
                .find_retirement(IssuesProjectId::new(project), IssuesStatusId::new(status))
                .await
                .unwrap()
        }
    };
    for status in [removed, pending] {
        let retired = decision(status).await.expect("a decision");
        assert_eq!(retired.decision(), RetirementDecision::Retired);
        assert_eq!(retired.mark(), RetirementMark::new(0));
    }
    assert_eq!(decision(to_do).await, None);
    assert_eq!(decision(doing).await, None);
    // No status of the workflow is retiring after the migration.
    let workflow = storage
        .workflows()
        .find(ProjectId::new(project))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(workflow.statuses().len(), 3);
    assert!(
        workflow
            .statuses()
            .iter()
            .all(|status| !status.is_retiring())
    );
    storage.close().await;
}
