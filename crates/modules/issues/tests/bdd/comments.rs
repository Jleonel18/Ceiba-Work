//! Step definitions of commenting an issue (E4-4, D49).

use ceiba_issues::application::{AddComment, AddCommentCommand, DeleteIssue, ListIssueComments};
use ceiba_issues::domain::{AccountId, Comment, IssueEvent, IssueId, OrganizationId};
use ceiba_kernel::Clock;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use futures::join;

use crate::{IssuesWorld, LastOperation, Rejection, project_id};

fn account(world: &IssuesWorld, username: &str) -> AccountId {
    *world
        .accounts
        .get(username)
        .unwrap_or_else(|| panic!("no account {username:?}"))
}

fn organization(world: &IssuesWorld, actor: AccountId) -> OrganizationId {
    world
        .elsewhere
        .get(&actor)
        .copied()
        .unwrap_or(world.organization)
}

/// The identifier of the issue with that key, or a new one when there is
/// none: an issue that does not exist.
pub fn issue_id(world: &IssuesWorld, key: &str) -> IssueId {
    let (project, number) = key
        .rsplit_once('-')
        .unwrap_or_else(|| panic!("not an issue key: {key:?}"));
    let number: u32 = number.parse().unwrap();
    world
        .issues
        .issues_of(project_id(world, project))
        .into_iter()
        .find(|issue| issue.number().get() == number)
        .map_or_else(|| IssueId::new(world.ids.fresh()), |issue| issue.id())
}

async fn write(
    world: &mut IssuesWorld,
    actor: AccountId,
    project: ceiba_issues::domain::ProjectId,
    issue: IssueId,
    body: String,
) -> Result<Comment, Rejection> {
    AddComment::new(
        &world.issues,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        organization(world, actor),
        project,
        AddCommentCommand { issue, body },
    )
    .await
    .map_err(Rejection::from)
}

async fn write_in(
    world: &mut IssuesWorld,
    username: &str,
    issue: &str,
    body: String,
) -> Result<Comment, Rejection> {
    let actor = account(world, username);
    let project = project_id(world, issue.split_once('-').map_or("", |(key, _)| key));
    let issue = issue_id(world, issue);
    write(world, actor, project, issue, body).await
}

// Writing a comment.

#[when(expr = "{string} comenta en la tarea {string} con el texto {string}")]
async fn comments(world: &mut IssuesWorld, username: String, issue: String, text: String) {
    let written = write_in(world, &username, &issue, text).await;
    world.commented = Some(written);
    world.last = Some(LastOperation::Commented);
}

#[when(expr = "{string} comenta en la tarea {string} con un texto de {int} caracteres")]
async fn comments_with_long_text(
    world: &mut IssuesWorld,
    username: String,
    issue: String,
    characters: usize,
) {
    let written = write_in(world, &username, &issue, "a".repeat(characters)).await;
    world.commented = Some(written);
    world.last = Some(LastOperation::Commented);
}

#[when(expr = "{string} comenta en la tarea {string} con un texto de {int} caracteres acentuados")]
async fn comments_with_accented_text(
    world: &mut IssuesWorld,
    username: String,
    issue: String,
    characters: usize,
) {
    let written = write_in(world, &username, &issue, "á".repeat(characters)).await;
    world.commented = Some(written);
    world.last = Some(LastOperation::Commented);
}

#[when(
    expr = "{string} comenta en la tarea {string} con un texto de solo espacios y saltos de línea"
)]
async fn comments_with_blank_text(world: &mut IssuesWorld, username: String, issue: String) {
    let written = write_in(world, &username, &issue, " \n\t ".to_owned()).await;
    world.commented = Some(written);
    world.last = Some(LastOperation::Commented);
}

#[when(
    expr = "{string} comenta en el proyecto {string} en la tarea {string} con el texto {string}"
)]
async fn comments_in_project(
    world: &mut IssuesWorld,
    username: String,
    project: String,
    issue: String,
    text: String,
) {
    let actor = account(world, &username);
    let project = project_id(world, &project);
    let issue = issue_id(world, &issue);
    let written = write(world, actor, project, issue, text).await;
    world.commented = Some(written);
    world.last = Some(LastOperation::Commented);
}

#[given(expr = "que el reloj avanza un segundo")]
async fn clock_advances(world: &mut IssuesWorld) {
    world.clock.set(
        world
            .clock
            .now()
            .saturating_add(std::time::Duration::from_secs(1)),
    );
}

#[given(expr = "que {string} comentó en la tarea {string} con el texto {string}")]
async fn commented(world: &mut IssuesWorld, username: String, issue: String, text: String) {
    let written = write_in(world, &username, &issue, text).await;
    assert!(written.is_ok(), "the comment was refused: {written:?}");
}

#[when(
    expr = "{string} comenta en la tarea {string} a la vez que {string} elimina la tarea {string}"
)]
async fn comments_while_deleting(
    world: &mut IssuesWorld,
    username: String,
    issue: String,
    other: String,
    other_issue: String,
) {
    let actor = account(world, &username);
    let other = account(world, &other);
    let organization = organization(world, actor);
    let project = project_id(world, issue.split_once('-').map_or("", |(key, _)| key));
    let target = issue_id(world, &issue);
    let other_target = issue_id(world, &other_issue);
    assert_eq!(target, other_target);
    let comment = AddComment::new(
        &world.issues,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
    );
    let deletion = DeleteIssue::new(
        &world.issues,
        &world.access,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
    );
    let (written, deleted) = join!(
        comment.execute(
            actor,
            organization,
            project,
            AddCommentCommand {
                issue: target,
                body: "Listo para revisar".to_owned(),
            },
        ),
        deletion.execute(other, organization, project, target, 0),
    );
    assert!(deleted.is_ok(), "the deletion failed: {deleted:?}");
    world.commented = Some(written.map_err(Rejection::from));
    world.last = Some(LastOperation::Commented);
}

// Reading the comments.

#[when(expr = "{string} consulta los comentarios de la tarea {string}")]
async fn lists_comments(world: &mut IssuesWorld, username: String, issue: String) {
    let actor = account(world, &username);
    let project = project_id(world, issue.split_once('-').map_or("", |(key, _)| key));
    let issue = issue_id(world, &issue);
    let listed = ListIssueComments::new(&world.issues, &world.access)
        .execute(actor, organization(world, actor), project, issue)
        .await
        .map_err(Rejection::from);
    world.listed_comments = Some(listed);
    world.last = Some(LastOperation::ListedComments);
}

fn listed(world: &IssuesWorld) -> &[Comment] {
    match world
        .listed_comments
        .as_ref()
        .expect("no comments were asked for")
    {
        Ok(comments) => comments,
        Err(rejection) => panic!("the comments were refused: {rejection:?}"),
    }
}

#[then(expr = "ve estos comentarios:")]
async fn sees_comments(world: &mut IssuesWorld, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let seen: Vec<Vec<String>> = listed(world)
        .iter()
        .map(|comment| {
            let author = world
                .accounts
                .iter()
                .find(|(_, account)| **account == comment.author_id())
                .map(|(username, _)| username.clone())
                .unwrap_or_default();
            vec![author, comment.body().to_owned()]
        })
        .collect();
    assert_eq!(seen, rows[1..].to_vec());
}

fn comments_of(world: &IssuesWorld, issue: &str) -> Vec<Comment> {
    world.issues.comments_of(issue_id(world, issue))
}

#[then(expr = "la tarea {string} tiene un comentario de {string} con el texto {string}")]
async fn has_comment_by(world: &mut IssuesWorld, issue: String, username: String, text: String) {
    let author = account(world, &username);
    let found = comments_of(world, &issue)
        .into_iter()
        .any(|comment| comment.author_id() == author && comment.body() == text);
    assert!(
        found,
        "the issue {issue} has no comment of {username}: {text:?}"
    );
}

#[then(expr = "la tarea {string} tiene un comentario de {string}")]
async fn has_comment(world: &mut IssuesWorld, issue: String, username: String) {
    let author = account(world, &username);
    assert!(
        comments_of(world, &issue)
            .iter()
            .any(|comment| comment.author_id() == author),
        "the issue {issue} has no comment of {username}"
    );
}

#[then(expr = "la tarea {string} tiene {int} comentarios")]
async fn has_comments(world: &mut IssuesWorld, issue: String, count: usize) {
    assert_eq!(comments_of(world, &issue).len(), count);
}

#[then(expr = "la tarea {string} no tiene comentarios")]
async fn has_no_comments(world: &mut IssuesWorld, issue: String) {
    assert!(comments_of(world, &issue).is_empty());
}

#[then(expr = "el comentario de {string} en la tarea {string} lleva la fecha del reloj en UTC")]
async fn comment_has_clock_date(world: &mut IssuesWorld, username: String, issue: String) {
    let author = account(world, &username);
    let comment = comments_of(world, &issue)
        .into_iter()
        .find(|comment| comment.author_id() == author)
        .unwrap_or_else(|| panic!("no comment of {username}"));
    assert_eq!(comment.created_at(), world.clock.now());
}

#[then(expr = "el comentario no se guardó en una tarea que ya estaba eliminada")]
async fn no_comment_on_deleted_issue(world: &mut IssuesWorld) {
    let issue = issue_id(world, "PC-1");
    assert!(world.issues.is_deleted(issue), "the issue was not deleted");
    match world.commented.as_ref().expect("no comment was attempted") {
        Ok(comment) => assert!(
            world
                .issues
                .comments_of(issue)
                .iter()
                .any(|stored| stored.id() == comment.id()),
            "the comment that was accepted is not stored"
        ),
        Err(_) => assert!(
            world.issues.comments_of(issue).is_empty(),
            "a refused comment was stored"
        ),
    }
}

#[then(expr = "se emite el evento {string} por {string} para la tarea {string}")]
async fn emitted_event_for_issue(
    world: &mut IssuesWorld,
    event: String,
    username: String,
    issue: String,
) {
    let actor = account(world, &username);
    let issue = issue_id(world, &issue);
    let published = world.events.published();
    let matching = published
        .iter()
        .find(|published| {
            published.name() == event && published.actor() == actor && published.issue_id() == issue
        })
        .unwrap_or_else(|| panic!("no {event} by {username} for the issue"));
    if event == "IssueRanked" {
        let IssueEvent::IssueRanked {
            project_id, rank, ..
        } = matching
        else {
            panic!("the event named IssueRanked has another variant")
        };
        let stored = world
            .issues
            .issues_of(*project_id)
            .into_iter()
            .find(|stored| stored.id() == issue)
            .unwrap_or_else(|| panic!("the ranked issue is not stored"));
        assert_eq!(rank, stored.rank());
        assert!(world.issues.stored_event_ids().contains(&matching.id()));
    }
}
