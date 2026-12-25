//! The files of an issue (E4-6, D82): attach, list, read and remove. A file
//! travels as it is, as the whole body, with its name in the query; what it
//! is, its content says, and only the images that run nothing are answered
//! as what they are.

use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{RawQuery, State};
use axum::http::{HeaderName, StatusCode, header};
use ceiba_issues::application::{
    AttachFile, AttachFileCommand, ListAttachments, ReadAttachment, RemoveAttachment,
};
use ceiba_issues::domain::{Attachment, AttachmentId};
use ceiba_kernel::Id;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::Serialize;

use crate::error::ApiError;
use crate::error_mapping::attachment_not_found;
use crate::json::PathParams;
use crate::ports::IssuePorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

/// What a name keeps as it is inside `filename*` (RFC 8187, `attr-char`).
const NOT_IN_FILE_NAME: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

#[derive(Serialize)]
pub(crate) struct AttachmentResponse {
    attachment_id: String,
    issue_id: String,
    uploader_id: String,
    file_name: String,
    media_type: &'static str,
    /// Whether it has a preview.
    image: bool,
    /// In bytes.
    size: u64,
    created_at: String,
}

impl From<&Attachment> for AttachmentResponse {
    fn from(attachment: &Attachment) -> Self {
        Self {
            attachment_id: wire::id(attachment.id().as_id()),
            issue_id: wire::id(attachment.issue_id().as_id()),
            uploader_id: wire::id(attachment.uploader_id().as_id()),
            file_name: attachment.file_name().to_owned(),
            media_type: attachment.kind().media_type(),
            image: attachment.kind().is_image(),
            size: attachment.size(),
            created_at: wire::instant(attachment.created_at()),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct AttachmentsResponse {
    attachments: Vec<AttachmentResponse>,
}

/// The value of a parameter of the query, as it was sent.
pub(crate) fn parameter<'a>(query: Option<&'a str>, name: &str) -> Option<&'a str> {
    query?
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(known, _)| *known == name)
        .map(|(_, value)| value)
}

/// The name of the file, percent-encoded in `?name=`. Without it, or if it
/// is not text, the request is malformed.
fn name_asked(query: Option<&str>) -> Result<String, ApiError> {
    let name = parameter(query, "name").ok_or_else(ApiError::malformed_request)?;
    percent_decode_str(name)
        .decode_utf8()
        .map(std::borrow::Cow::into_owned)
        .map_err(|_| ApiError::malformed_request())
}

fn attachment_id(text: &str) -> Result<AttachmentId, ApiError> {
    text.parse::<Id>()
        .map(AttachmentId::new)
        .map_err(|_| attachment_not_found())
}

/// `GET /organizations/{org}/projects/{project}/issues/{issue}/attachments`:
/// the files of the issue, from the oldest to the newest.
pub(crate) async fn list<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
) -> Result<([(HeaderName, String); 1], Json<AttachmentsResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    let attachments = ListAttachments::new(ports.issues(), ports.issue_access())
        .execute(actor, organization, project, issue)
        .await?;
    Ok((
        [session::no_store()],
        Json(AttachmentsResponse {
            attachments: attachments.iter().map(AttachmentResponse::from).collect(),
        }),
    ))
}

/// `POST /organizations/{org}/projects/{project}/issues/{issue}/attachments?name=…`:
/// attaches the body of the request and answers what was stored.
pub(crate) async fn add<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
    RawQuery(query): RawQuery,
    content: Result<Bytes, BytesRejection>,
) -> Result<
    (
        StatusCode,
        [(HeaderName, String); 1],
        Json<AttachmentResponse>,
    ),
    ApiError,
> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let file_name = name_asked(query.as_deref())?;
    let content = content.map_err(|rejection| match rejection.status() {
        StatusCode::PAYLOAD_TOO_LARGE => ApiError::payload_too_large(),
        _ => ApiError::malformed_request(),
    })?;
    let ports = &*state.ports;
    let attachment = AttachFile::new(
        ports.issues(),
        ports.issue_access(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
        state.config.attachment_bytes_per_organization,
    )
    .execute(
        actor,
        organization,
        project,
        AttachFileCommand {
            issue,
            file_name: &file_name,
            content: &content,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(AttachmentResponse::from(&attachment)),
    ))
}

/// `GET /organizations/{org}/projects/{project}/issues/{issue}/attachments/{attachment}`:
/// the content of a file. An image is shown and the rest is downloaded, as
/// everything with `?download=1`. Whatever it is, the browser neither
/// guesses another type nor runs anything of it.
pub(crate) async fn content<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue, attachment)): PathParams<(
        String,
        String,
        String,
        String,
    )>,
    RawQuery(query): RawQuery,
) -> Result<([(HeaderName, String); 5], Vec<u8>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let attachment = attachment_id(&attachment)?;
    let ports = &*state.ports;
    let (attachment, content) = ReadAttachment::new(ports.issues(), ports.issue_access())
        .execute(actor, organization, project, issue, attachment)
        .await?;
    let downloads = parameter(query.as_deref(), "download") == Some("1");
    let shown = attachment.kind().is_image() && !downloads;
    let disposition = if shown { "inline" } else { "attachment" };
    let file_name = utf8_percent_encode(attachment.file_name(), NOT_IN_FILE_NAME);
    Ok((
        [
            session::no_store(),
            (
                header::CONTENT_TYPE,
                attachment.kind().media_type().to_owned(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("{disposition}; filename*=UTF-8''{file_name}"),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; sandbox".to_owned(),
            ),
        ],
        content,
    ))
}

/// `DELETE /organizations/{org}/projects/{project}/issues/{issue}/attachments/{attachment}`:
/// removes a file and its content.
pub(crate) async fn remove<P: IssuePorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project, issue, attachment)): PathParams<(
        String,
        String,
        String,
        String,
    )>,
) -> Result<StatusCode, ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, actor.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let attachment = attachment_id(&attachment)?;
    let ports = &*state.ports;
    RemoveAttachment::new(
        ports.issues(),
        ports.issue_access(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(actor, organization, project, issue, attachment)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_name_is_read_from_the_query() {
        assert_eq!(
            name_asked(Some("x=1&name=m%C3%A1s%20a%2Bb%26.txt")).unwrap(),
            "más a+b&.txt"
        );
        assert_eq!(name_asked(Some("name=")).unwrap(), "");
        for query in [None, Some("nombre=a"), Some("name=%FF%FE")] {
            assert!(name_asked(query).is_err(), "{query:?}");
        }
    }

    #[test]
    fn a_name_cannot_leave_its_header() {
        let name = "a\"; b=c\r\nx: y 🌱.txt";
        let encoded = utf8_percent_encode(name, NOT_IN_FILE_NAME).to_string();
        assert_eq!(encoded, "a%22%3B%20b%3Dc%0D%0Ax%3A%20y%20%F0%9F%8C%B1.txt");
    }
}
