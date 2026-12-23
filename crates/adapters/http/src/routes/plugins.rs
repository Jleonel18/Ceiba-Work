//! `/plugins`, the catalogue; `/organizations/{org}/plugins`, what an
//! organization uses Ceiba for and the plugins it wants (E11-4, D71); and
//! the data of those it no longer uses (E11-2, D79).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_plugins::application::ports::PluginChoiceRepository as _;
use ceiba_plugins::application::{
    ChoosePlugins, ChoosePluginsCommand, ErasePluginData, ViewPlugins,
};
use ceiba_plugins::domain::{Plugin, PluginChoice, Selection, WorkspaceUse};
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
}

/// `GET /plugins`: every plugin of the installation (E11-1), in the order
/// they are offered; in local mode, without those that need a server. No session: the first
/// person chooses before having an account.
pub(crate) async fn catalogue<P: PluginPorts>(
    State(state): State<AppState<P>>,
) -> Json<CatalogueResponse> {
    let choices = state.ports.plugin_choices();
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
}

impl From<Option<PluginChoice>> for ChoiceResponse {
    fn from(choice: Option<PluginChoice>) -> Self {
        let Some(choice) = choice else {
            return Self {
                r#use: None,
                chosen: Vec::new(),
                revision: 0,
            };
        };
        let selection = choice.selection();
        Self {
            r#use: Some(selection.workspace_use().id()),
            chosen: selection.plugins().map(Plugin::id).collect(),
            revision: choice.revision(),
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
    let view = ViewPlugins::new(ports.plugin_choices(), ports.plugin_access())
        .execute(
            wire::plugins_actor(actor.account_id),
            wire::plugins_organization_id(&organization)?,
        )
        .await?;
    let response = ViewResponse {
        choice: view.choice.into(),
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
    let choice = ChoosePlugins::new(
        ports.plugin_choices(),
        ports.plugin_access(),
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
    Ok(([session::no_store()], Json(Some(choice).into())))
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
