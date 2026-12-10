//! Step definitions of the comments of an issue in its panel (E4-4, D49).

use ceiba_ui::gateway::{IssueComment, IssueId};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::{Board, IssueCommentError, IssueCommentNotice, IssuePanel};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::{Msg, Screen};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, account_of};

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn board(world: &UiWorld) -> &Board {
    page(world).board()
}

fn panel(world: &UiWorld) -> &IssuePanel {
    board(world)
        .panel()
        .expect("the panel of a task is not open")
}

fn issue_id(world: &UiWorld, key: &str) -> IssueId {
    board(world)
        .issues()
        .iter()
        .find(|issue| issue.key == key)
        .unwrap_or_else(|| panic!("no issue {key:?} on the board"))
        .id
        .clone()
}

// The comments the scenario starts with.

#[given(expr = "que la tarea {string} tiene estos comentarios:")]
fn has_comments(world: &mut UiWorld, key: String, step: &Step) {
    // The interface is not open yet: the issue is read from the fake
    // server, which is what the panel will see.
    let project_key = key.rsplit_once('-').expect("an issue key").0.to_owned();
    let issue = world.server.with_project(&project_key, |project| {
        project
            .issues
            .iter()
            .find(|issue| issue.key == key)
            .map(|issue| issue.id.clone())
            .expect("the issue")
    });
    let rows = step.table.as_ref().expect("a table").rows.clone();
    for row in rows.iter().skip(1) {
        let comment = IssueComment {
            id: format!("comment-{}", world.server.new_id()),
            author: account_of(&row[0]),
            body: row[1].clone(),
        };
        world
            .server
            .comments
            .borrow_mut()
            .push((issue.clone(), comment));
    }
}

#[given(expr = "que el servidor falla una vez al dar los comentarios de una tarea")]
fn comments_fail_once(world: &mut UiWorld) {
    world.server.fail_next(
        Call::ListComments,
        ceiba_ui::gateway::GatewayError::Unreachable,
    );
}

// Opening the panel and reading them.

#[then(expr = "se piden los comentarios de la tarea {string}")]
fn requests_comments(world: &mut UiWorld, _issue: String) {
    assert!(
        world.server.count(Call::ListComments) >= 1,
        "no comments were asked for"
    );
}

#[then(expr = "el panel muestra el comentario de {string} con el texto {string}")]
fn shows_comment(world: &mut UiWorld, username: String, text: String) {
    let author = account_of(&username);
    let comments = match panel(world).comments() {
        Loadable::Loaded(comments) => comments,
        other => panic!("the comments are not loaded: {other:?}"),
    };
    assert!(
        comments
            .iter()
            .any(|comment| comment.author == author && comment.body == text),
        "the comment of {username} is not shown: {comments:?}"
    );
}

#[when(expr = "pulsa «Reintentar» en el aviso de los comentarios")]
async fn retries_comments(world: &mut UiWorld) {
    world.send(Msg::RetryCommentsPressed).await;
}

#[then(expr = "el panel avisa de que no se pudieron cargar los comentarios")]
fn says_comments_failed(world: &mut UiWorld) {
    assert_eq!(panel(world).comments(), &Loadable::Failed);
}

// Writing one.

#[when(expr = "escribe el comentario {string}")]
async fn writes_comment(world: &mut UiWorld, text: String) {
    world.send(Msg::IssueCommentTyped(text)).await;
}

#[when(expr = "pulsa «Comentar»")]
async fn sends_comment(world: &mut UiWorld) {
    world.send(Msg::IssueCommentSubmitted).await;
}

#[then(expr = "se pide comentar en la tarea {string} el texto {string}")]
fn requests_comment(world: &mut UiWorld, key: String, text: String) {
    let issue = issue_id(world, &key);
    let sent = world.server.comment_requests.borrow();
    assert!(
        sent.iter()
            .any(|(asked, body)| *asked == issue && body == &text),
        "no comment was asked for: {sent:?}"
    );
}

#[then(expr = "la caja del comentario está vacía")]
fn box_is_empty(world: &mut UiWorld) {
    assert_eq!(panel(world).comment_draft(), "");
}

#[then(expr = "la caja del comentario conserva el texto {string}")]
fn box_keeps(world: &mut UiWorld, text: String) {
    assert_eq!(panel(world).comment_draft(), text);
}

#[then(expr = "el panel señala que el comentario está vacío")]
fn says_comment_empty(world: &mut UiWorld) {
    assert_eq!(panel(world).comment_error(), Some(IssueCommentError::Empty));
}

#[then(expr = "no se envía ninguna petición para comentar")]
fn sends_nothing(world: &mut UiWorld) {
    let held = world
        .held
        .iter()
        .filter(|command| matches!(command, ceiba_ui::Command::AddIssueComment(..)))
        .count();
    assert_eq!(world.server.comment_requests.borrow().len() + held, 0);
}

#[then(expr = "se envió una sola petición para comentar")]
fn sends_once(world: &mut UiWorld) {
    let held = world
        .held
        .iter()
        .filter(|command| matches!(command, ceiba_ui::Command::AddIssueComment(..)))
        .count();
    assert_eq!(world.server.comment_requests.borrow().len() + held, 1);
}

#[then(expr = "los comentarios se han pedido {int} veces")]
fn comments_requested(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::ListComments), times);
}

#[then(expr = "el panel avisa de que el comentario es demasiado largo")]
fn says_comment_too_long(world: &mut UiWorld) {
    assert_eq!(
        panel(world).comment_error(),
        Some(IssueCommentError::TooLong)
    );
}

#[then(expr = "el panel avisa de que no sabemos si se guardó el comentario")]
fn says_comment_unreachable(world: &mut UiWorld) {
    assert_eq!(
        panel(world).comment_notice(),
        Some(IssueCommentNotice::Unreachable)
    );
}

#[then(expr = "el panel no ofrece comentar")]
fn no_comment_box(world: &mut UiWorld) {
    assert!(!page(world).writes());
}

// What the server answers.

#[given(expr = "que el servidor rechaza el siguiente comentario con {string}")]
fn comments_rejected(world: &mut UiWorld, code: String) {
    world.server.fail_next(
        Call::AddComment,
        ceiba_ui::gateway::GatewayError::Code(code),
    );
}

#[given(expr = "que el servidor no responde al siguiente comentario")]
fn comments_unreachable(world: &mut UiWorld) {
    world.server.fail_next(
        Call::AddComment,
        ceiba_ui::gateway::GatewayError::Unreachable,
    );
}
