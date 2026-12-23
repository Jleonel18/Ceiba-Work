//! `/organizations/{org}/access-tokens`: the personal tokens of whoever asks
//! (E1-12, D73).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_identity::application::{
    AccessTokenSummary, CheckOrganizationPermission, CreateAccessToken, ListAccessTokens,
    RevokeAccessToken,
};
use ceiba_identity::domain::{AccessLevel, AccessTokenId, AccessTokenStatus, OrganizationAction};
use ceiba_kernel::Id;
use ceiba_plugins::application::IsPluginChosen;
use ceiba_plugins::domain::Plugin;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::error_mapping;
use crate::json::{JsonBody, PathParams};
use crate::ports::PluginPorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct AccessTokenResponse {
    id: String,
    name: String,
    /// `read` or `write`.
    access: &'static str,
    /// `active`, `password_changed`, `revoked` or `expired`.
    status: &'static str,
    created_at: String,
    expires_at: String,
}

impl From<AccessTokenSummary> for AccessTokenResponse {
    fn from(token: AccessTokenSummary) -> Self {
        Self {
            id: wire::id(token.id.as_id()),
            name: token.name,
            access: token.access.id(),
            status: match token.status {
                AccessTokenStatus::Active => "active",
                AccessTokenStatus::PasswordChanged => "password_changed",
                AccessTokenStatus::Revoked => "revoked",
                AccessTokenStatus::Expired => "expired",
            },
            created_at: wire::instant(token.created_at),
            expires_at: wire::instant(token.expires_at),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct AccessTokensResponse {
    /// Whether an assistant can connect with a token: the person works in
    /// the organization and it uses the MCP plugin (E14-7).
    on: bool,
    tokens: Vec<AccessTokenResponse>,
}

/// `GET /organizations/{org}/access-tokens`.
pub(crate) async fn list<P: PluginPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
) -> Result<([(HeaderName, String); 1], Json<AccessTokensResponse>), ApiError> {
    let ports = &*state.ports;
    let tokens = ListAccessTokens::new(ports.accounts(), ports.access_tokens(), ports.clock())
        .execute(session.account_id, wire::organization_id(&organization)?)
        .await?;
    let works_here = CheckOrganizationPermission::new(ports.accounts(), ports.organizations())
        .execute(
            session.account_id,
            wire::organization_id(&organization)?,
            OrganizationAction::UseProjects,
        )
        .await?;
    let on = works_here
        && IsPluginChosen::new(ports.plugin_choices())
            .execute(wire::plugins_organization_id(&organization)?, Plugin::Mcp)
            .await?;
    Ok((
        [session::no_store()],
        Json(AccessTokensResponse {
            on,
            tokens: tokens.into_iter().map(Into::into).collect(),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct CreateRequest {
    name: String,
    access: String,
}

#[derive(Serialize)]
pub(crate) struct CreatedResponse {
    /// Shown this once: only its hash is kept.
    token: String,
    #[serde(flatten)]
    summary: AccessTokenResponse,
}

/// `POST /organizations/{org}/access-tokens`.
pub(crate) async fn create<P: PluginPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<CreateRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<CreatedResponse>), ApiError> {
    let organization = wire::organization_id(&organization)?;
    let access =
        AccessLevel::from_id(&request.access).ok_or_else(error_mapping::unknown_access_level)?;
    let ports = &*state.ports;
    let created = CreateAccessToken::new(
        ports.accounts(),
        ports.organizations(),
        ports.access_tokens(),
        ports.tokens(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization, &request.name, access)
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(CreatedResponse {
            token: created.token.expose().to_owned(),
            summary: created.summary.into(),
        }),
    ))
}

/// `DELETE /organizations/{org}/access-tokens/{id}`. Someone else's, one
/// that does not exist and an identifier that is not a UUID get the same
/// 404.
pub(crate) async fn revoke<P: PluginPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, id)): PathParams<(String, String)>,
) -> Result<(StatusCode, [(HeaderName, String); 1]), ApiError> {
    let organization = wire::organization_id(&organization)?;
    let id = id
        .parse::<Id>()
        .map_err(|_| error_mapping::access_token_not_found())?;
    let ports = &*state.ports;
    RevokeAccessToken::new(
        ports.access_tokens(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization, AccessTokenId::new(id))
    .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}
