//! `/organizations/{org}/email`: what whoever asks gets by email (E15-3,
//! D75).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_email::application::{ChangePreference, EmailSettings, ViewEmailSettings};
use ceiba_email::domain::{AccountId, OrganizationId, Preference};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::error_mapping;
use crate::json::{JsonBody, PathParams};
use crate::ports::EmailPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct EmailResponse {
    /// Whether the organization uses the plugin.
    on: bool,
    /// Whether the server has a mail server to send with.
    can_send: bool,
    /// Where they go; `null` if the account has no address.
    address: Option<String>,
    wanted: bool,
    /// `es` or `en`.
    language: &'static str,
}

fn place(organization: &str, actor: &Actor) -> Result<(AccountId, OrganizationId), ApiError> {
    Ok((
        AccountId::new(actor.account_id.as_id()),
        OrganizationId::new(wire::organization_id(organization)?.as_id()),
    ))
}

/// `GET /organizations/{org}/email`.
pub(crate) async fn show<P: EmailPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
) -> Result<([(HeaderName, String); 1], Json<EmailResponse>), ApiError> {
    let (actor, organization) = place(&organization, &actor)?;
    let ports = &*state.ports;
    let settings = ViewEmailSettings::new(ports.email_preferences(), ports.email_core())
        .execute(actor, organization)
        .await?;
    let (on, preference, address) = match settings {
        EmailSettings::Off => (false, Preference::default(), None),
        EmailSettings::On {
            preference,
            address,
        } => (true, preference, address),
    };
    Ok((
        [session::no_store()],
        Json(EmailResponse {
            on,
            can_send: on && ports.can_send_email(),
            address,
            wanted: preference.wanted,
            language: preference.language.as_tag(),
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct ChangeRequest {
    wanted: bool,
    /// `es` or `en`.
    language: String,
}

/// `PUT /organizations/{org}/email`.
pub(crate) async fn change<P: EmailPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<ChangeRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1]), ApiError> {
    let (actor, organization) = place(&organization, &actor)?;
    let language = request.language.parse();
    let preference = Preference {
        wanted: request.wanted,
        language: language.map_err(|_| error_mapping::unknown_language())?,
    };
    let ports = &*state.ports;
    ChangePreference::new(ports.email_preferences(), ports.email_core())
        .execute(actor, organization, preference)
        .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}
