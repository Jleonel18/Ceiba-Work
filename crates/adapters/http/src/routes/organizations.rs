//! `/organizations`: founding the first organization (E1-1).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use ceiba_identity::application::{FoundOrganization, FoundOrganizationCommand};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::JsonBody;
use crate::ports::IdentityPorts;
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
