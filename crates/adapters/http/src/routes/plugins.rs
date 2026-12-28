//! `/plugins`, the catalogue; `/organizations/{org}/plugins`, what an
//! organization uses Ceiba for and the plugins it wants (E11-4, D71);
//! the data of those it no longer uses (E11-2, D79); the program of one that
//! is downloaded (E11-5, D93); and
//! `/organizations/{org}/projects/{project}/plugins`, which of them a project
//! uses (E11-3, D80).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_plugins::application::ports::{PluginChoiceRepository as _, PluginPrograms as _};
use ceiba_plugins::application::{
    ChoosePlugins, ChoosePluginsCommand, ChosenPlugins, DownloadPlugin, ErasePluginData,
    TurnProjectPlugin, ViewPlugins, ViewProjectPlugins,
};
use ceiba_plugins::domain::{Plugin, PluginChoice, ProjectPlugin, Selection, WorkspaceUse};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::error_mapping;
use crate::json::{JsonBody, PathParams};
use crate::ports::PluginPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct CatalogueResponse {
    plugins: Vec<PluginResponse>,
}

#[derive(Serialize)]
struct PluginResponse {
    id: &'static str,
    /// Whether this version has it.
    ready: bool,
    for_teams: bool,
    suggested_to_teams: bool,
    needs: Option<&'static str>,
    /// Whether it works with a program that is downloaded (E11-5).
    apart: bool,
}

/// `GET /plugins`: every plugin of the installation (E11-1), in the order
/// they are offered; in local mode, without those that need a server. No session: the first
/// person chooses before having an account.
pub(crate) async fn catalogue<P: PluginPorts>(
    State(state): State<AppState<P>>,
) -> Json<CatalogueResponse> {
    let choices = state.ports.plugin_choices();
    let programs = state.ports.plugin_programs();
    let plugins = choices
        .installed()
        .iter()
        .filter(|plugin| !(state.config.local_mode && plugin.needs_server()))
        .map(|plugin| PluginResponse {
            id: plugin.id(),
            ready: plugin.is_ready(),
            for_teams: plugin.is_for_teams(),
            suggested_to_teams: plugin.is_suggested_to_teams(),
            needs: plugin.needs().map(Plugin::id),
            apart: programs.is_apart(plugin),
        })
        .collect();
    Json(CatalogueResponse { plugins })
}

/// `use` is null and `revision` 0 if the organization never chose.
#[derive(Serialize)]
pub(crate) struct ChoiceResponse {
    r#use: Option<&'static str>,
    chosen: Vec<&'static str>,
    revision: u32,
    /// Those chosen whose program is not on the computer (E11-5).
    missing: Vec<&'static str>,
}

impl ChoiceResponse {
    fn new(choice: Option<PluginChoice>, missing: Vec<Plugin>) -> Self {
        let Some(choice) = choice else {
            return Self {
                r#use: None,
                chosen: Vec::new(),
                revision: 0,
                missing: Vec::new(),
            };
        };
        let selection = choice.selection();
        Self {
            r#use: Some(selection.workspace_use().id()),
            chosen: selection.plugins().map(Plugin::id).collect(),
            revision: choice.revision(),
            missing: missing.into_iter().map(Plugin::id).collect(),
        }
    }
}

/// What `GET` answers: the choice and the plugins out of it that still
/// have data of the organization, installed or not.
#[derive(Serialize)]
pub(crate) struct ViewResponse {
    #[serde(flatten)]
    choice: ChoiceResponse,
    kept: Vec<&'static str>,
}

#[derive(Deserialize)]
pub(crate) struct ChooseRequest {
    r#use: String,
    chosen: Vec<String>,
    /// The one of the last answer; 0 the first time.
    revision: u32,
}

/// `GET /organizations/{org}/plugins`.
pub(crate) async fn show<P: PluginPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
) -> Result<([(HeaderName, String); 1], Json<ViewResponse>), ApiError> {
    let ports = &*state.ports;
    let view = ViewPlugins::new(
        ports.plugin_choices(),
        ports.plugin_access(),
        ports.plugin_programs(),
    )
    .execute(
        wire::plugins_actor(actor.account_id),
        wire::plugins_organization_id(&organization)?,
    )
    .await?;
    let response = ViewResponse {
        choice: ChoiceResponse::new(view.choice, view.missing),
        kept: view.kept.into_iter().map(Plugin::id).collect(),
    };
    Ok(([session::no_store()], Json(response)))
}

/// `PUT /organizations/{org}/plugins`: the whole choice, in place of the
/// one there was.
pub(crate) async fn choose<P: PluginPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<ChooseRequest>,
) -> Result<([(HeaderName, String); 1], Json<ChoiceResponse>), ApiError> {
    let organization = wire::plugins_organization_id(&organization)?;
    let workspace_use =
        WorkspaceUse::from_id(&request.r#use).ok_or_else(error_mapping::unknown_use)?;
    let plugins = request
        .chosen
        .iter()
        .map(|id| Plugin::from_id(id).ok_or_else(error_mapping::unknown_plugin))
        .collect::<Result<Vec<_>, _>>()?;
    let ports = &*state.ports;
    let ChosenPlugins { choice, missing } = ChoosePlugins::new(
        ports.plugin_choices(),
        ports.plugin_access(),
        ports.plugin_programs(),
        ports.clock(),
        ports.ids(),
    )
    .execute(ChoosePluginsCommand {
        actor: wire::plugins_actor(actor.account_id),
        organization,
        selection: Selection::new(workspace_use, plugins)?,
        seen_revision: request.revision,
    })
    .await?;
    let response = ChoiceResponse::new(Some(choice), missing);
    Ok(([session::no_store()], Json(response)))
}

/// `POST /organizations/{org}/plugins/{plugin}/download`: answers when the
/// program is on the computer, which may take minutes.
pub(crate) async fn download<P: PluginPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, plugin)): PathParams<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::plugins_organization_id(&organization)?;
    let plugin = Plugin::from_id(&plugin).ok_or_else(error_mapping::unknown_plugin)?;
    let ports = &*state.ports;
    DownloadPlugin::new(
        ports.plugin_choices(),
        ports.plugin_access(),
        ports.plugin_programs(),
    )
    .execute(wire::plugins_actor(actor.account_id), organization, plugin)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /organizations/{org}/plugins/{plugin}/data`: everything a plugin
/// the organization does not use had stored for it.
pub(crate) async fn erase_data<P: PluginPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, plugin)): PathParams<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::plugins_organization_id(&organization)?;
    let plugin = Plugin::from_id(&plugin).ok_or_else(error_mapping::unknown_plugin)?;
    let ports = &*state.ports;
    ErasePluginData::new(
        ports.plugin_choices(),
        ports.plugin_access(),
        ports.clock(),
        ports.ids(),
    )
    .execute(wire::plugins_actor(actor.account_id), organization, plugin)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub(crate) struct ProjectPluginsResponse {
    /// Those the organization uses that go by project, in the order of the
    /// catalogue.
    plugins: Vec<ProjectPluginResponse>,
}

#[derive(Serialize)]
struct ProjectPluginResponse {
    id: &'static str,
    on: bool,
}

type ProjectPlugins = ([(HeaderName, String); 1], Json<ProjectPluginsResponse>);

fn project_plugins(plugins: Vec<ProjectPlugin>) -> ProjectPlugins {
    let plugins = plugins.into_iter().map(|one| ProjectPluginResponse {
        id: one.plugin.id(),
        on: one.on,
    });
    let response = ProjectPluginsResponse {
        plugins: plugins.collect(),
    };
    ([session::no_store()], Json(response))
}

/// `GET /organizations/{org}/projects/{project}/plugins`, for its admins.
pub(crate) async fn show_in_project<P: PluginPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<ProjectPlugins, ApiError> {
    let ports = &*state.ports;
    let plugins = ViewProjectPlugins::new(ports.plugin_choices(), ports.project_plugin_access())
        .execute(
            wire::plugins_actor(actor.account_id),
            wire::plugins_organization_id(&organization)?,
            wire::plugins_project_id(&project)?,
        )
        .await?;
    Ok(project_plugins(plugins))
}

#[derive(Deserialize)]
pub(crate) struct TurnRequest {
    on: bool,
}

/// `PUT /organizations/{org}/projects/{project}/plugins/{plugin}`: turns it
/// on or off in the project, and answers all of them.
pub(crate) async fn turn_in_project<P: PluginPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, plugin)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<TurnRequest>,
) -> Result<ProjectPlugins, ApiError> {
    let organization = wire::plugins_organization_id(&organization)?;
    let project = wire::plugins_project_id(&project)?;
    let plugin = Plugin::from_id(&plugin).ok_or_else(error_mapping::unknown_plugin)?;
    let ports = &*state.ports;
    let plugins = TurnProjectPlugin::new(
        ports.plugin_choices(),
        ports.project_plugin_access(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        wire::plugins_actor(actor.account_id),
        organization,
        project,
        plugin,
        request.on,
    )
    .await?;
    Ok(project_plugins(plugins))
}
