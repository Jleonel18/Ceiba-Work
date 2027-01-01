//! `/organizations/{org}/members`: who belongs, expelling and readmitting
//! them, and appointing and removing admins (E1-6, E1-7, E18-4).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_identity::application::{
    ChangeOrganizationRole, ExpelMember, ListMembers, ReadmitMember,
};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::IdentityPorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct MembersResponse {
    members: Vec<MemberResponse>,
}

#[derive(Serialize)]
pub(crate) struct MemberResponse {
    account_id: String,
    username: String,
    role: &'static str,
    active: bool,
    expelled: bool,
    /// Left on their own (E18-9). Only for those who see it, as `expelled`.
    left: bool,
    email: Option<String>,
}

/// `GET /organizations/{org}/members`: the members in the order the use case
/// gives, with the email only where the use case lets the actor see it.
/// Personal data, so no cache keeps it.
pub(crate) async fn list<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
) -> Result<([(HeaderName, String); 1], Json<MembersResponse>), ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    let members = ListMembers::new(ports.accounts(), ports.organizations())
        .execute(session.account_id, organization)
        .await?;
    let body = MembersResponse {
        members: members
            .into_iter()
            .map(|member| MemberResponse {
                account_id: wire::id(member.account_id.as_id()),
                username: member.username,
                role: wire::role(member.role),
                active: member.active,
                expelled: member.expelled,
                left: member.left,
                email: member.email,
            })
            .collect(),
    };
    Ok(([session::no_store()], Json(body)))
}

/// `POST /organizations/{org}/members/{username}/expulsion`. On someone who
/// left it keeps them from coming back with the team code (E18-9).
pub(crate) async fn expel<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, username)): PathParams<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    ExpelMember::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization, &username)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /organizations/{org}/members/{username}/expulsion`.
pub(crate) async fn readmit<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, username)): PathParams<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    ReadmitMember::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization, &username)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(crate) struct ChangeRoleRequest {
    /// Read as text so that an unknown role is `unknown_organization_role`
    /// (422).
    role: String,
}

/// `PUT /organizations/{org}/members/{username}/role`.
pub(crate) async fn change_role<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, username)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<ChangeRoleRequest>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let role = wire::parse_role(&request.role)?;
    let ports = &*state.ports;
    ChangeOrganizationRole::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization, &username, role)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
