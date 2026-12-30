//! `/organizations/{org}/ownership-transfer`: the Owner offers the ownership
//! to another member, who accepts or rejects it (E18-5, D102).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_identity::application::{
    AnswerOwnershipTransfer, CancelOwnershipTransfer, OfferOwnership, ViewOwnershipTransfer,
};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::IdentityPorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct OwnershipTransferResponse {
    /// `null` when there is none, or when it is not for the actor to see.
    transfer: Option<TransferResponse>,
}

#[derive(Serialize)]
struct TransferResponse {
    id: String,
    offered_by: String,
    recipient: String,
    expires_at: String,
}

/// `GET /organizations/{org}/ownership-transfer`: the pending transfer, for
/// the Owner and for the recipient. No cache keeps it.
pub(crate) async fn show<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
) -> Result<([(HeaderName, String); 1], Json<OwnershipTransferResponse>), ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    let transfer =
        ViewOwnershipTransfer::new(ports.accounts(), ports.organizations(), ports.clock())
            .execute(session.account_id, organization)
            .await?;
    let body = OwnershipTransferResponse {
        transfer: transfer.map(|transfer| TransferResponse {
            id: transfer.id.as_id().to_string(),
            offered_by: transfer.offered_by,
            recipient: transfer.recipient,
            expires_at: wire::instant(transfer.expires_at),
        }),
    };
    Ok(([session::no_store()], Json(body)))
}

#[derive(Deserialize)]
pub(crate) struct OfferRequest {
    username: String,
}

/// `POST /organizations/{org}/ownership-transfer`.
pub(crate) async fn offer<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<OfferRequest>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let ports = &*state.ports;
    OfferOwnership::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization, &request.username)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /organizations/{org}/ownership-transfer/{transfer}`: the Owner
/// cancels the one named, never another that took its place.
pub(crate) async fn cancel<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, transfer)): PathParams<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let transfer = wire::ownership_transfer_id(&transfer);
    let ports = &*state.ports;
    CancelOwnershipTransfer::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(session.account_id, organization, transfer)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /organizations/{org}/ownership-transfer/{transfer}/acceptance`:
/// the recipient becomes the Owner, and who offered it an Admin.
pub(crate) async fn accept<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, transfer)): PathParams<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let transfer = wire::ownership_transfer_id(&transfer);
    let ports = &*state.ports;
    AnswerOwnershipTransfer::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .accept(session.account_id, organization, transfer)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /organizations/{org}/ownership-transfer/{transfer}/rejection`.
pub(crate) async fn reject<P: IdentityPorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, transfer)): PathParams<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let organization = wire::organization_id(&organization)?;
    let transfer = wire::ownership_transfer_id(&transfer);
    let ports = &*state.ports;
    AnswerOwnershipTransfer::new(
        ports.accounts(),
        ports.organizations(),
        ports.events(),
        ports.clock(),
        ports.ids(),
    )
    .reject(session.account_id, organization, transfer)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
