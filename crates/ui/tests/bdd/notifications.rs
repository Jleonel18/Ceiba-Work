//! Steps of the bell with the notifications of the person (E9-2, D72).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{BoardIssue, GatewayError, IssueId, Notification, NotificationReason};
use ceiba_ui::screens::project::{ProjectTab, ProjectView};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::Call;

/// Keeps a notification of `actor` about an issue of the project `APP`.
fn notify(world: &UiWorld, actor: &str, reason: NotificationReason, key: &str) {
    let (project, issue) = world.server.with_project("APP", |project| {
        let issue = project.issues.iter().find(|issue| issue.key == key);
        (project.id.clone(), issue.cloned().expect("the issue"))
    });
    let notification = Notification {
        id: world.server.new_id(),
        reason,
        actor: actor.to_owned(),
        project,
        issue: issue.id,
        issue_key: issue.key,
        issue_title: issue.title,
        occurred_at: "2026-12-22T15:00:00Z".to_owned(),
        read: false,
    };
    let mut kept = world.server.notifications.borrow_mut();
    kept.insert(0, notification);
}

fn shown(world: &UiWorld) -> &[Notification] {
    let bell = world.app().bell();
    bell.notifications().expect("there is no bell")
}

#[given(expr = "que {string} mencionó a la persona en {string}")]
fn mentioned(world: &mut UiWorld, actor: String, key: String) {
    notify(world, &actor, NotificationReason::Mentioned, &key);
}

#[given(expr = "que {string} asignó a la persona la tarea {string}")]
fn assigned(world: &mut UiWorld, actor: String, key: String) {
    notify(world, &actor, NotificationReason::Assigned, &key);
}

#[when(expr = "a la persona le avisan que {string} comentó {string}")]
fn commented(world: &mut UiWorld, actor: String, key: String) {
    notify(world, &actor, NotificationReason::Commented, &key);
}

#[when(expr = "{string} menciona a la persona en la tarea nueva {string}")]
fn mentioned_in_new(world: &mut UiWorld, actor: String, key: String) {
    world.server.with_project("APP", |project| {
        let last = project.issues.last().expect("an issue").clone();
        project.issues.push(BoardIssue {
            id: IssueId(format!("issue-{key}")),
            key: key.clone(),
            number: last.number + 1,
            ..last
        });
    });
    notify(world, &actor, NotificationReason::Mentioned, &key);
}

#[when("mira la campana")]
async fn looks(world: &mut UiWorld) {
    world.send(Msg::BellOpened).await;
}

#[when(expr = "pulsa el aviso de {string}")]
async fn presses(world: &mut UiWorld, key: String) {
    let mut shown = shown(world).iter();
    let pressed = shown.find(|shown| shown.issue_key == key);
    let id = pressed.expect("the notification").id.clone();
    world.send(Msg::NotificationPressed(id)).await;
}

#[when("marca todos los avisos como leídos")]
async fn marks_all(world: &mut UiWorld) {
    world.send(Msg::MarkAllReadPressed).await;
}

#[when(regex = "^el servidor no puede (marcar|dar) los avisos$")]
fn fails_once(world: &mut UiWorld, what: String) {
    let call = if what == "dar" {
        Call::Notifications
    } else {
        Call::MarkNotificationsRead
    };
    world.server.fail_next(call, GatewayError::Unreachable);
}

#[then(expr = "la campana muestra {string} con {int} sin leer")]
fn shows(world: &mut UiWorld, expected: String, unread: usize) {
    let told: Vec<String> = shown(world)
        .iter()
        .map(|shown| {
            let did = match shown.reason {
                NotificationReason::Assigned => "asignó",
                NotificationReason::Mentioned => "mencionó",
                NotificationReason::Commented => "comentó",
                NotificationReason::Attached => "adjuntó",
                NotificationReason::StatusChanged(_) => "cambió",
            };
            format!("{} {did} {}", shown.actor, shown.issue_key)
        })
        .collect();
    assert_eq!(told.join(", "), expected);
    assert_eq!(world.app().bell().unread(), unread);
}

#[then(expr = "la campana tiene {int} sin leer")]
fn has_unread(world: &mut UiWorld, unread: usize) {
    assert_eq!(shown(world).len().min(unread), unread);
    assert_eq!(world.app().bell().unread(), unread);
}

#[then("no hay campana")]
fn no_bell(world: &mut UiWorld) {
    assert_eq!(world.app().bell().notifications(), None);
}

#[then(regex = r"^los avisos se pidieron (\d+) ve(?:z|ces)$")]
fn asked(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::Notifications), times);
}

#[then(regex = r"^el servidor tiene (\d+) avisos? sin leer$")]
fn server_unread(world: &mut UiWorld, unread: usize) {
    let kept = world.server.notifications.borrow();
    assert_eq!(kept.iter().filter(|kept| !kept.read).count(), unread);
}

#[then(expr = "ve abierta la tarea {string} en su tablero")]
fn issue_open(world: &mut UiWorld, key: String) {
    let ceiba_ui::Screen::Project(ProjectView::Loaded(page)) = world.app().screen() else {
        panic!("expected an open project");
    };
    assert_eq!(page.tab(), ProjectTab::Board);
    let panel = page.board().panel().expect("the panel is not open");
    let issue = page.board().issue(panel.issue()).expect("the issue");
    assert_eq!(issue.key, key);
}

#[given(regex = r#"^que la persona tiene (\d+) avisos? sin leer en "([^"]+)"$"#)]
#[when(regex = r#"^la persona pasa a tener (\d+) avisos? sin leer en "([^"]+)"$"#)]
fn unread_in(world: &mut UiWorld, unread: usize, organization: String) {
    let mut kept = world.server.unread_in.borrow_mut();
    kept.insert(organization, unread);
}

#[when("el servidor no puede decir los avisos de cada organización")]
fn cannot_count(world: &mut UiWorld) {
    let server = &world.server;
    server.fail_next(Call::UnreadNotifications, GatewayError::Unreachable);
}

#[when("el servidor cierra la sesión al preguntar los avisos de cada organización")]
fn session_ends(world: &mut UiWorld) {
    let ended = crate::support::refusal("invalid_session".to_owned());
    world.server.fail_next(Call::UnreadNotifications, ended);
}

#[then(regex = r#"^el menú muestra (\d+) avisos? sin leer en "([^"]+)"$"#)]
fn menu_tells(world: &mut UiWorld, unread: usize, organization: String) {
    let id = world.server.organizations.borrow()[&organization].clone();
    assert_eq!(world.app().unread_in(&id), unread);
}

#[then(regex = "^el avatar( no)? lleva un punto$")]
fn avatar_dot(world: &mut UiWorld, without: String) {
    assert_eq!(world.app().has_unread_elsewhere(), without.is_empty());
}

#[then(regex = r"^los avisos de cada organización se pidieron (\d+) ve(?:z|ces)$")]
fn asked_of_each(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::UnreadNotifications), times);
}
