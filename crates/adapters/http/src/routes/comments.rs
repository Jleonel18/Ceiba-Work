//! The comments of an issue (E4-4, D49): read them and write one. They hang
//! from the issue, as its status does, and answer with the comment as it was
//! stored; the rules of the body and the permissions live in the use cases.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_issues::application::{AddComment, AddCommentCommand, ListIssueComments};
use ceiba_issues::domain::Comment;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::json::{JsonBody, PathParams};
use crate::ports::IssuePorts;
use crate::session::{self, CurrentSession};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
pub(crate) struct CommentResponse {
    comment_id: String,
    issue_id: String,
    author_id: String,
    body: String,
    created_at: String,
}

impl From<&Comment> for CommentResponse {
    fn from(comment: &Comment) -> Self {
        Self {
            comment_id: wire::id(comment.id().as_id()),
            issue_id: wire::id(comment.issue_id().as_id()),
            author_id: wire::id(comment.author_id().as_id()),
            body: comment.body().to_owned(),
            created_at: wire::instant(comment.created_at()),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct CommentsResponse {
    comments: Vec<CommentResponse>,
}

#[derive(Deserialize)]
pub(crate) struct NewCommentRequest {
    /// Markdown, as the member wrote it. Missing or not text is a malformed
    /// body (400); text with only spaces is `comment_body_missing` (422).
    body: String,
}

/// `GET /organizations/{org}/projects/{project}/issues/{issue}/comments`
/// (E4-4, D49): the comments of the issue, from the oldest to the newest.
pub(crate) async fn list<P: IssuePorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
) -> Result<([(HeaderName, String); 1], Json<CommentsResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, session.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    let comments = ListIssueComments::new(ports.issues(), ports.issue_access())
        .execute(actor, organization, project, issue)
        .await?;
    Ok((
        [session::no_store()],
        Json(CommentsResponse {
            comments: comments.iter().map(CommentResponse::from).collect(),
        }),
    ))
}

/// `POST /organizations/{org}/projects/{project}/issues/{issue}/comments`
/// (E4-4, D49): writes a comment and answers it as it was stored.
pub(crate) async fn add<P: IssuePorts>(
    State(state): State<AppState<P>>,
    session: CurrentSession,
    PathParams((organization, project, issue)): PathParams<(String, String, String)>,
    JsonBody(request): JsonBody<NewCommentRequest>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<CommentResponse>), ApiError> {
    let (actor, organization, project) =
        wire::issue_place(&organization, &project, session.account_id)?;
    let issue = wire::issue_id(&issue)?;
    let ports = &*state.ports;
    let comment = AddComment::new(
        ports.issues(),
        ports.issue_access(),
        ports.issue_events(),
        ports.clock(),
        ports.ids(),
    )
    .execute(
        actor,
        organization,
        project,
        AddCommentCommand {
            issue,
            body: request.body,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [session::no_store()],
        Json(CommentResponse::from(&comment)),
    ))
}
