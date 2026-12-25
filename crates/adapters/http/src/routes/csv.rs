//! Exporting and importing the issues of a project as CSV (E8-5). A file
//! that is imported is not trusted: nothing of it goes into a header, a log
//! or the message of an error.

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{RawQuery, State};
use axum::http::{HeaderName, StatusCode, header};
use axum::response::{IntoResponse, Response};
use ceiba_search::application::{
    ExportIssues, ImportIssues, ImportPreview, ImportReport, LookAtImport, RowFailure,
};
use ceiba_search::domain::Separator;
use serde::Serialize;

use super::attachments::parameter;
use super::search::{decoded, language};
use crate::error::ApiError;
use crate::error_mapping::row_problem_code;
use crate::json::PathParams;
use crate::ports::SearchPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::throttle;
use crate::wire;

#[derive(Serialize)]
struct PreviewResponse {
    rows: usize,
    ready: usize,
    missing_statuses: Vec<String>,
    can_create_statuses: bool,
    unknown_people: Vec<String>,
    unknown_sprints: Vec<String>,
    unknown_versions: Vec<String>,
    ignored_columns: Vec<String>,
    problems: Vec<ProblemResponse>,
}

#[derive(Serialize)]
struct ProblemResponse {
    row: u32,
    code: &'static str,
}

#[derive(Serialize)]
struct ReportResponse {
    created: usize,
    failed: Vec<FailureResponse>,
}

#[derive(Serialize)]
struct FailureResponse {
    row: u32,
    code: &'static str,
    /// The issue is there, though not with all the row asked for.
    created: bool,
}

impl From<ImportPreview> for PreviewResponse {
    fn from(preview: ImportPreview) -> Self {
        Self {
            rows: preview.rows,
            ready: preview.ready,
            missing_statuses: preview.missing_statuses,
            can_create_statuses: preview.can_create_statuses,
            unknown_people: preview.unknown_people,
            unknown_sprints: preview.unknown_sprints,
            unknown_versions: preview.unknown_versions,
            ignored_columns: preview.ignored_columns,
            problems: preview
                .problems
                .into_iter()
                .map(|RowFailure { row, problem, .. }| ProblemResponse {
                    row,
                    code: row_problem_code(problem),
                })
                .collect(),
        }
    }
}

impl From<ImportReport> for ReportResponse {
    fn from(report: ImportReport) -> Self {
        Self {
            created: report.created,
            failed: report
                .failed
                .into_iter()
                .map(|failure| FailureResponse {
                    row: failure.row,
                    code: row_problem_code(failure.problem),
                    created: failure.created,
                })
                .collect(),
        }
    }
}

/// `comma` when missing; another one is a malformed request.
fn separator(query: Option<&str>) -> Result<Separator, ApiError> {
    match parameter(query, "separator") {
        None | Some("comma") => Ok(Separator::Comma),
        Some("semicolon") => Ok(Separator::Semicolon),
        Some(_) => Err(ApiError::malformed_request()),
    }
}

/// A parameter that is `true` or `false`, and `false` when missing.
fn flag(query: Option<&str>, name: &str) -> Result<bool, ApiError> {
    match parameter(query, name) {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(_) => Err(ApiError::malformed_request()),
    }
}

/// `GET /organizations/{org}/projects/{project}/export?q=&language=&separator=`:
/// the issues of the query as `<KEY>.csv`. Without `q`, every issue.
pub(crate) async fn export<P: SearchPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    RawQuery(query): RawQuery,
) -> Result<(StatusCode, [(HeaderName, String); 4], String), ApiError> {
    let (actor, organization, project) =
        wire::search_place(&organization, &project, actor.account_id)?;
    let language = language(query.as_deref())?;
    let separator = separator(query.as_deref())?;
    let text = decoded(query.as_deref(), "q")?.unwrap_or_default();
    let ports = &*state.ports;
    let exported = ExportIssues::new(
        ports.searchable_issues(),
        ports.search_access(),
        ports.clock(),
    )
    .execute(actor, organization, project, &text, language, separator)
    .await?;
    // The key of a project is only uppercase letters and digits. Written as
    // that of an attached file, which is how the desktop reads it.
    let disposition = format!("attachment; filename*=UTF-8''{}.csv", exported.project_key);
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            session::no_store(),
        ],
        exported.csv,
    ))
}

/// `POST /organizations/{org}/projects/{project}/import?apply=&create_statuses=`
/// with the file as the body: with `apply=true` its issues are created,
/// otherwise it only says what would happen.
///
/// Looking spends one write of the account's budget (D51), as any `POST`.
/// Creating spends one for every 10 rows, asked for once the use case has
/// checked the permission and read the file, before anything is created.
pub(crate) async fn import<P: SearchPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    RawQuery(query): RawQuery,
    content: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    let account = actor.account_id.as_id();
    let (actor, organization, project) =
        wire::search_place(&organization, &project, actor.account_id)?;
    let apply = flag(query.as_deref(), "apply")?;
    let create_statuses = flag(query.as_deref(), "create_statuses")?;
    let content = content.map_err(|rejection| {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ApiError::payload_too_large()
        } else {
            ApiError::malformed_request()
        }
    })?;
    let ports = &*state.ports;
    let (target, access) = (ports.import_target(), ports.search_access());
    if !apply {
        let preview = LookAtImport::new(target, access)
            .execute(actor, organization, project, &content, create_statuses)
            .await?;
        let body = Json(PreviewResponse::from(preview));
        return Ok(([session::no_store()], body).into_response());
    }
    let import = ImportIssues::new(target, access);
    let file = import.read(actor, organization, project, &content).await?;
    throttle::spend_writes_of(&state, account, file.rows()).await?;
    let report = import.import(file, create_statuses).await?;
    let body = Json(ReportResponse::from(report));
    Ok(([session::no_store()], body).into_response())
}
