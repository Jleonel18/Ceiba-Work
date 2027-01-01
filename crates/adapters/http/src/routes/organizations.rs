//! `/organizations`: founding the first organization (E1-1) and joining
//! another one (E18-2); `/account/organizations`: founding one more with the
//! account of the session (E18-1); and `/organizations/{org}/name` (E18-8)
//! and `/organizations/{org}/departure` (E18-9).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use ceiba_identity::application::{
    FoundAnotherOrganization, FoundOrganization, FoundOrganizationCommand, JoinOrganization,
    LeaveOrganization, RenameOrganization,
};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::IdentityPorts;
use crate::session::CurrentSession;
use crate::state::AppState;
use crate::wire;

#[derive(Deserialize)]
pub(crate) struct FoundRequest {
    username: String,
    email: String,
    password: String,
    organization_name: String,
}

#[derive(Serialize)]
pub(crate) struct FoundResponse {
    account_id: String,
    organization_id: String,
}

/// `POST /organizations`: the first person of the server creates their
/// account and their organization, and becomes its Owner.
pub(crate) async fn found<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    JsonBody(request): JsonBody<FoundRequest>,
) -> Result<(StatusCode, Json<FoundResponse>), ApiError> {
    let ports = &*state.ports;
    let _permit = state.password_checks.acquire()?;
    let founded = FoundOrganization::new(
        ports.organizations(),
        ports.hasher(),
        ports.events(),
        ports.clock(),
        ports.ids(),
        ports.team_codes(),
    )
    .execute(FoundOrganizationCommand {
        username: request.username,
        email: request.email,
        password: request.password,
        organization_name: request.organization_name,
    })
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(FoundResponse {
            account_id: wire::id(founded.account_id.as_id()),
            organization_id: wire::id(founded.organization_id.as_id()),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct FoundAnotherRequest {
    organization_name: String,
}

/// An organization the person of the session has just entered or renamed.
#[derive(Serialize)]
pub(crate) struct NamedResponse {
    organization_id: String,
    name: String,
}

/// `POST /account/organizations`: the person of the session founds one more
/// organization and becomes its Owner.
pub(crate) async fn found_another<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    JsonBody(request): JsonBody<FoundAnotherRequest>,
) -> Result<(StatusCode, Json<NamedResponse>), ApiError> {
    let ports = &*state.ports;
    let founded = FoundAnotherOrganization::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
        ports.team_codes(),
        state.config.max_owned_organizations,
    )
    .execute(session.account_id, &request.organization_name)
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(NamedResponse {
            organization_id: wire::id(founded.id.as_id()),
            name: founded.name,
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct JoinRequest {
    team_code: String,
}

/// `POST /organizations/join`: the person of the session joins one more
/// organization as a Member, with its team code.
pub(crate) async fn join<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    JsonBody(request): JsonBody<JoinRequest>,
) -> Result<(StatusCode, Json<NamedResponse>), ApiError> {
    let ports = &*state.ports;
    let joined = JoinOrganization::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, &request.team_code)
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(NamedResponse {
            organization_id: wire::id(joined.id.as_id()),
            name: joined.name,
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct RenameRequest {
    name: String,
    /// The name the person was looking at: an Admin is told when it is no
    /// longer that one (D108).
    current_name: String,
}

/// `PUT /organizations/{org}/name`: the Owner or an Admin changes the name.
pub(crate) async fn rename<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<RenameRequest>,
) -> Result<Json<NamedResponse>, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    let renamed = RenameOrganization::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        session.account_id,
        organization,
        &request.name,
        &request.current_name,
    )
    .await?;
    Ok(Json(NamedResponse {
        organization_id: wire::id(renamed.id.as_id()),
        name: renamed.name,
    }))
}

/// `POST /organizations/{org}/departure`: the person of the session leaves
/// the organization.
pub(crate) async fn leave<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    LeaveOrganization::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
