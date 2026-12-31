//! `/me`: who the requests act as and where they belong (E13-3): the
//! account of the session, or the local account in local mode (D63).

use axum::Json;
use axum::extract::State;
use axum::http::HeaderName;
use ceiba_identity::application::{ListMyOrganizations, ViewMyAccount};
use serde::Serialize;

use crate::error::ApiError;
use crate::ports::IdentityPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct MeResponse {
    account_id: String,
    username: String,
    email: Option<String>,
    organizations: Vec<OrganizationResponse>,
    /// Whether this server lets people found organizations (E18-1), so the
    /// client only offers it where it does.
    may_found_organizations: bool,
}

#[derive(Serialize)]
pub(crate) struct OrganizationResponse {
    id: String,
    name: String,
    role: &'static str,
    expelled: bool,
}

/// `GET /me`: the account the request acts as and its organizations, so the
/// client knows whom it shows and which organization to ask for things.
/// Personal data, so no cache keeps it.
pub(crate) async fn show<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
) -> Result<([(HeaderName, String); 1], Json<MeResponse>), ApiError> {
    let ports = &*state.ports;
    let account = ViewMyAccount::new(ports.accounts())
        .execute(actor.account_id)
        .await?;
    // The account was just authenticated or found; it can only be
    // missing if it vanished in between.
    let Some(account) = account else {
        return Err(ApiError::invalid_session());
    };
    let organizations = ListMyOrganizations::new(ports.organizations())
        .execute(actor.account_id)
        .await?;
    let body = MeResponse {
        account_id: wire::id(account.account_id.as_id()),
        username: account.username,
        email: account.email,
        organizations: organizations
            .into_iter()
            .map(|organization| OrganizationResponse {
                id: wire::id(organization.id.as_id()),
                name: organization.name,
                role: wire::role(organization.role),
                expelled: organization.expelled,
            })
            .collect(),
        may_found_organizations: !state.config.local_mode
            && state.config.max_owned_organizations > 0,
    };
    Ok(([session::no_store()], Json(body)))
}
