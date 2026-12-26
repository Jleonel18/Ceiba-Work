//! The search of the issues of a project with a query (E8-1).

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::HeaderName;
use ceiba_kernel::Language;
use ceiba_search::application::SearchIssues;
use percent_encoding::percent_decode_str;
use serde::Serialize;

use crate::error::ApiError;
use crate::json::PathParams;
use crate::ports::SearchPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct SearchResponse {
    /// In the order of the query; the client already has the issues.
    issue_ids: Vec<String>,
    /// The query as it is written in the language asked.
    query: String,
}

/// A parameter of the query string, decoded. One that is not text is a
/// malformed request.
pub(crate) fn decoded(query: Option<&str>, name: &str) -> Result<Option<String>, ApiError> {
    query
        .unwrap_or_default()
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(known, _)| *known == name)
        .map(|(_, value)| {
            percent_decode_str(value)
                .decode_utf8()
                .map(std::borrow::Cow::into_owned)
                .map_err(|_| ApiError::malformed_request())
        })
        .transpose()
}

/// The `language` of the answer: Spanish when missing. It only chooses the
/// words of a query; another one is a malformed request.
pub(crate) fn language(query: Option<&str>) -> Result<Language, ApiError> {
    decoded(query, "language")?.map_or(Ok(Language::Spanish), |text| {
        text.parse().map_err(|_| ApiError::malformed_request())
    })
}

/// `GET /organizations/{org}/projects/{project}/search?q=&language=`: the
/// issues the query finds. Without `q`, every issue.
pub(crate) async fn run<P: SearchPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    RawQuery(query): RawQuery,
) -> Result<([(HeaderName, String); 1], Json<SearchResponse>), ApiError> {
    let (actor, organization, project) =
        wire::search_place(&organization, &project, actor.account_id)?;
    let language = language(query.as_deref())?;
    let text = decoded(query.as_deref(), "q")?.unwrap_or_default();
    let ports = &*state.ports;
    let found = SearchIssues::new(
        ports.searchable_issues(),
        ports.search_access(),
        ports.clock(),
    )
    .execute(actor, organization, project, &text)
    .await?;
    Ok((
        [session::no_store()],
        Json(SearchResponse {
            issue_ids: found
                .issues
                .iter()
                .map(|issue| wire::id(issue.as_id()))
                .collect(),
            query: found.query.written(language),
        }),
    ))
}
