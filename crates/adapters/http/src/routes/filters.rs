//! The saved filters of a project (E8-2): list, save, edit and delete them.

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::{HeaderName, StatusCode};
use ceiba_kernel::{Id, Language};
use ceiba_search::application::{DeleteFilter, EditFilter, FilterDraft, ListFilters, SaveFilter};
use ceiba_search::domain::{FilterId, SavedFilter};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::error_mapping;
use crate::json::{JsonBody, PathParams};
use crate::ports::SearchPorts;
use crate::routes::search::language;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct FilterResponse {
    filter_id: String,
    name: String,
    /// Written in the language asked.
    query: String,
    columns: Vec<&'static str>,
    shared: bool,
    owner_id: String,
    revision: u64,
}

impl FilterResponse {
    fn new(filter: &SavedFilter, language: Language) -> Self {
        Self {
            filter_id: wire::id(filter.id().as_id()),
            name: filter.name().as_str().to_owned(),
            query: filter.query().written(language),
            columns: filter
                .columns()
                .as_slice()
                .iter()
                .map(|column| column.as_str())
                .collect(),
            shared: filter.is_shared(),
            owner_id: wire::id(filter.owner_id().as_id()),
            revision: filter.revision(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct FiltersResponse {
    filters: Vec<FilterResponse>,
}

#[derive(Deserialize)]
pub(crate) struct SaveFilterRequest {
    name: String,
    query: String,
    /// The default ones when missing.
    columns: Option<Vec<String>>,
    #[serde(default)]
    shared: bool,
}

#[derive(Deserialize)]
pub(crate) struct EditFilterRequest {
    name: String,
    query: String,
    /// The ones it has when missing.
    columns: Option<Vec<String>>,
    shared: bool,
    revision: u64,
}

/// One that is not a UUID is no filter.
fn filter_id(text: &str) -> Result<FilterId, ApiError> {
    text.parse::<Id>()
        .map(FilterId::new)
        .map_err(|_| error_mapping::filter_not_found())
}

/// `GET /organizations/{org}/projects/{project}/filters?language=`: the
/// actor's own and the shared ones.
pub(crate) async fn list<P: SearchPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    RawQuery(query): RawQuery,
) -> Result<([(HeaderName, String); 1], Json<FiltersResponse>), ApiError> {
    let (actor, organization, project) =
        wire::search_place(&organization, &project, actor.account_id)?;
    let language = language(query.as_deref())?;
    let ports = &*state.ports;
    let filters = ListFilters::new(ports.saved_filters(), ports.search_access())
        .execute(actor, organization, project)
        .await?;
    Ok((
        [session::no_store()],
        Json(FiltersResponse {
            filters: filters
                .iter()
                .map(|filter| FilterResponse::new(filter, language))
                .collect(),
        }),
    ))
}

/// `POST /organizations/{org}/projects/{project}/filters?language=`.
pub(crate) async fn create<P: SearchPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    RawQuery(query): RawQuery,
    JsonBody(body): JsonBody<SaveFilterRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<FilterResponse>), ApiError> {
    let (actor, organization, project) =
        wire::search_place(&organization, &project, actor.account_id)?;
    let language = language(query.as_deref())?;
    let ports = &*state.ports;
    let filter = SaveFilter::new(
        ports.saved_filters(),
        ports.search_access(),
        ports.filter_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        FilterDraft {
            name: body.name,
            query: body.query,
            columns: body.columns,
            shared: body.shared,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(FilterResponse::new(&filter, language)),
    ))
}

/// `PUT /organizations/{org}/projects/{project}/filters/{filter}?language=`.
pub(crate) async fn edit<P: SearchPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, filter)): PathParams<(String, String, String)>,
    RawQuery(query): RawQuery,
    JsonBody(body): JsonBody<EditFilterRequest>,
) -> Result<([(HeaderName, String); 1], Json<FilterResponse>), ApiError> {
    let (actor, organization, project) =
        wire::search_place(&organization, &project, actor.account_id)?;
    let filter = filter_id(&filter)?;
    let language = language(query.as_deref())?;
    let ports = &*state.ports;
    let filter = EditFilter::new(
        ports.saved_filters(),
        ports.search_access(),
        ports.filter_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        filter,
        body.revision,
        FilterDraft {
            name: body.name,
            query: body.query,
            columns: body.columns,
            shared: body.shared,
        },
    )
    .await?;
    Ok((
        [session::no_store()],
        Json(FilterResponse::new(&filter, language)),
    ))
}

/// `DELETE /organizations/{org}/projects/{project}/filters/{filter}`.
pub(crate) async fn delete<P: SearchPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, filter)): PathParams<(String, String, String)>,
) -> Result<(StatusCode, [(HeaderName, String); 1]), ApiError> {
    let (actor, organization, project) =
        wire::search_place(&organization, &project, actor.account_id)?;
    let filter = filter_id(&filter)?;
    let ports = &*state.ports;
    DeleteFilter::new(
        ports.saved_filters(),
        ports.search_access(),
        ports.filter_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(actor, organization, project, filter)
    .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}
