//! `POST /mcp`: where the assistant of a person connects (E14-7, D73). It
//! speaks MCP over HTTP with a personal token, without sessions: each
//! message has its answer, as JSON.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use ceiba_identity::domain::AccessLevel;
use ceiba_mcp::application::{Answer, AnswerStatus, Incoming, Serve};
use ceiba_mcp::domain::Caller;
use serde_json::Value;

use crate::bearer::Bearer;
use crate::error::ApiError;
use crate::json::JsonBody;
use crate::ports::McpPorts;
use crate::session;
use crate::state::AppState;
use crate::throttle;

pub(crate) async fn receive<P: McpPorts>(
    State(state): State<AppState<P>>,
    Bearer(bearer): Bearer,
    headers: HeaderMap,
    JsonBody(body): JsonBody<Value>,
) -> Result<Response, ApiError> {
    let caller = Caller {
        account: bearer.account_id.as_id(),
        organization: bearer.organization_id.as_id(),
        may_change: bearer.access == AccessLevel::Write,
    };
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let incoming = Incoming {
        body: &body,
        version: header("mcp-protocol-version"),
        method: header("mcp-method"),
        name: header("mcp-name"),
    };
    let serve = Serve::new(state.ports.mcp_core());
    // Every message is a POST, so the method does not tell a write (D51).
    if serve.changes_something(&caller, &incoming).await? {
        throttle::spend_write(&state, caller.account).await?;
    }
    let answer = serve.execute(&caller, incoming).await?;
    let no_store = [session::no_store()];
    Ok(match answer {
        Answer::Accepted => (StatusCode::ACCEPTED, no_store).into_response(),
        Answer::Message(status, message) => {
            let status = match status {
                AnswerStatus::Ok => StatusCode::OK,
                AnswerStatus::BadRequest => StatusCode::BAD_REQUEST,
                AnswerStatus::NotFound => StatusCode::NOT_FOUND,
            };
            (status, no_store, Json(message)).into_response()
        }
    })
}
