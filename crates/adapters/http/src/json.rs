use axum::Json;
use axum::extract::{FromRequest, FromRequestParts, Path, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

use crate::error::ApiError;

/// The largest body the router reads (D28). No request of the API needs
/// more, except a conversation with the AI (D76) and an attached file (D82), and a bigger one would only cost the server memory.
pub(crate) const MAX_BODY_BYTES: usize = 64 * 1024;

/// A JSON request body. Anything else (not JSON, a missing field, a wrong
/// type, another content type) is a 400 `malformed_request` in the standard
/// error format, so axum's plain-text rejections never reach the client and
/// a malformed request never reaches a use case. A body over
/// [`MAX_BODY_BYTES`] is a 413 `payload_too_large`: reading stops at the
/// limit.
pub(crate) struct JsonBody<T>(pub T);

impl<S, T> FromRequest<S> for JsonBody<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(request, state)
            .await
            .map_err(|rejection| match rejection.status() {
                // Raised by `DefaultBodyLimit`, before the body is parsed.
                StatusCode::PAYLOAD_TOO_LARGE => ApiError::payload_too_large(),
                _ => ApiError::malformed_request(),
            })?;
        Ok(Self(value))
    }
}

/// A field of a body that is there, even as `null`: `Some(None)`. One that
/// is not there stays `None` through `#[serde(default)]`.
pub(crate) fn present<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

/// Parameters of the path. A segment that cannot be decoded is answered as
/// a path that does not exist, in the standard error format.
pub(crate) struct PathParams<T>(pub T);

impl<S, T> FromRequestParts<S> for PathParams<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Path(value) = Path::<T>::from_request_parts(parts, state)
            .await
            .map_err(|_| ApiError::not_found())?;
        Ok(Self(value))
    }
}
