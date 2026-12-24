//! Steps of the rules of a project (E2-6, D86).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{BoardIssue, IssueId, IssueType, ProjectRules};
use ceiba_ui::screens::project::{DetailsNotice, ProjectDialog, ProjectRule, RulesForm};
use ceiba_ui::screens::versions::VersionNotice;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::Call;
use crate::versions::page;

fn rules_of(parallel: &str, subtasks: &str, open: &str) -> ProjectRules {
    ProjectRules {
        parallel_sprints: parallel == "sí",
        delete_with_subtasks: subtasks == "sí",
        release_with_open_issues: open == "sí",
    }
}

fn form(world: &UiWorld) -> &RulesForm {
    match page(world).dialog() {
        Some(ProjectDialog::Rules(form)) => form,
        other => panic!("expected the rules, got {other:?}"),
    }
}

fn change(world: &mut UiWorld, key: &str, set: impl FnOnce(&mut ProjectRules)) {
    world.server.with_project(key, |project| {
        set(&mut project.rules);
        project.revision += 1;
    });
}

#[given(expr = "que el proyecto {string} permite sprints en paralelo")]
#[when(expr = "otro admin permite los sprints en paralelo en el proyecto {string}")]
fn parallel(world: &mut UiWorld, key: String) {
    change(world, &key, |rules| rules.parallel_sprints = true);
}

#[given(expr = "que el proyecto {string} no deja borrar tareas con subtareas")]
#[when(expr = "otro admin impide borrar tareas con subtareas en el proyecto {string}")]
fn subtasks_stay(world: &mut UiWorld, key: String) {
    change(world, &key, |rules| rules.delete_with_subtasks = false);
}

#[given(expr = "que el proyecto {string} no deja publicar con tareas abiertas")]
#[when(expr = "otro admin impide publicar con tareas abiertas en el proyecto {string}")]
fn no_open_releases(world: &mut UiWorld, key: String) {
    change(world, &key, |rules| rules.release_with_open_issues = false);
}

#[given("que el servidor no responde al siguiente cambio de reglas")]
fn answer_lost(world: &mut UiWorld) {
    world
        .server
        .lost
        .borrow_mut()
        .push(Call::ChangeProjectRules);
}

#[when("pulsa «Reglas»")]
async fn press_rules(world: &mut UiWorld) {
    world.send(Msg::ProjectRulesPressed).await;
}

#[when(
    regex = r#"^elige sprints en paralelo "(sí|no)", borrar con subtareas "(sí|no)" y publicar con tareas abiertas "(sí|no)"$"#
)]
async fn chooses(world: &mut UiWorld, parallel: String, subtasks: String, open: String) {
    let wanted = rules_of(&parallel, &subtasks, &open);
    let now = form(world).rules();
    for (rule, changes) in [
        (
            ProjectRule::ParallelSprints,
            wanted.parallel_sprints != now.parallel_sprints,
        ),
        (
            ProjectRule::DeleteWithSubtasks,
            wanted.delete_with_subtasks != now.delete_with_subtasks,
        ),
        (
            ProjectRule::ReleaseWithOpenIssues,
            wanted.release_with_open_issues != now.release_with_open_issues,
        ),
    ] {
        if changes {
            world.send(Msg::ProjectRuleToggled(rule)).await;
        }
    }
}

#[when("guarda las reglas")]
async fn saves(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[then(
    regex = r#"^el modal de reglas tiene sprints en paralelo "(sí|no)", borrar con subtareas "(sí|no)" y publicar con tareas abiertas "(sí|no)"$"#
)]
fn dialog_has(world: &mut UiWorld, parallel: String, subtasks: String, open: String) {
    assert_eq!(form(world).rules(), rules_of(&parallel, &subtasks, &open));
}

#[then(
    regex = r#"^el servidor tiene en el proyecto "([^"]+)" sprints en paralelo "(sí|no)", borrar con subtareas "(sí|no)" y publicar con tareas abiertas "(sí|no)"$"#
)]
fn server_has(world: &mut UiWorld, key: String, parallel: String, subtasks: String, open: String) {
    let expected = rules_of(&parallel, &subtasks, &open);
    let stored = world.server.with_project(&key, |project| project.rules);
    assert_eq!(stored, expected);
    // The page keeps them: what it offers depends on them.
    assert_eq!(page(world).project().rules, expected);
}

#[then("el modal de reglas avisa de que el proyecto cambió")]
fn changed_meanwhile(world: &mut UiWorld) {
    assert_eq!(form(world).notice(), Some(DetailsNotice::ChangedMeanwhile));
}

#[then("el modal de reglas avisa de que no se guardaron")]
fn failed(world: &mut UiWorld) {
    assert!(matches!(
        form(world).notice(),
        Some(DetailsNotice::Failed(_))
    ));
}

#[then("no hay ningún modal del proyecto")]
fn no_dialog(world: &mut UiWorld) {
    assert_eq!(page(world).dialog(), None);
}

// Deleting with subtasks

#[then(regex = r"^el panel avisa de que también se eliminan? (\d+) subtareas?$")]
fn warns(world: &mut UiWorld, count: usize) {
    let panel = page(world).board().panel().expect("the panel");
    assert!(panel.is_confirming_delete());
    assert_eq!(panel.doomed_subtasks(), count);
}

#[when(expr = "otra persona añade en el servidor la subtarea {string} a {string}")]
fn someone_adds(world: &mut UiWorld, key: String, parent: String) {
    let id = IssueId(world.server.new_id());
    world.server.with_project("PC", |project| {
        let parent = project
            .issues
            .iter()
            .find(|issue| issue.key == parent)
            .expect("the parent")
            .clone();
        let number = project.next_issue;
        project.next_issue += 1;
        project.issues.push(BoardIssue {
            id,
            key,
            number,
            issue_type: IssueType::Subtask,
            parent: Some(parent.id.clone()),
            ..parent
        });
    });
}

#[then(expr = "se pide eliminar la tarea {string} con {int} subtarea")]
fn asked_to_delete(world: &mut UiWorld, key: String, count: usize) {
    assert_eq!(world.server.deleted_keys.borrow().as_slice(), [key]);
    assert_eq!(world.server.accepted_subtasks.borrow().as_slice(), [count]);
}

// Releasing

#[then("la confirmación de publicar no pregunta a dónde va lo abierto")]
fn asks_nothing(world: &mut UiWorld) {
    assert!(page(world).versions().releasing().is_some());
    assert!(!page(world).asks_release_destination());
}

#[then("ve el aviso de que la versión tiene tareas abiertas")]
fn sees_open(world: &mut UiWorld) {
    let versions = page(world).versions();
    assert_eq!(versions.notice(), Some(VersionNotice::OpenIssues));
    assert_eq!(versions.releasing(), None);
}

// Parallel sprints

#[given(expr = "que el proyecto {string} tiene los sprints activos {string}")]
fn active_sprints(world: &mut UiWorld, key: String, names: String) {
    for name in names.split(", ") {
        crate::sprints::add_active_sprint(&world.server, &key, name.to_owned());
    }
}

#[then(expr = "el tablero ofrece los sprints activos {string}")]
fn offers(world: &mut UiWorld, names: String) {
    let offered: Vec<_> = page(world)
        .board()
        .active_sprints()
        .iter()
        .map(|sprint| sprint.name.as_str())
        .collect();
    assert_eq!(offered.join(", "), names);
}

#[when(expr = "elige en el tablero el sprint {string}")]
async fn chooses_sprint(world: &mut UiWorld, name: String) {
    let sprint = page(world)
        .board()
        .active_sprints()
        .iter()
        .find(|sprint| sprint.name == name)
        .map(|sprint| sprint.id.clone())
        .expect("an active sprint");
    world.send(Msg::BoardSprintChosen(sprint)).await;
}

#[then(regex = r#"^el tablero enseña las tareas del sprint "([^"]+)": "([^"]+)"$"#)]
fn shows(world: &mut UiWorld, name: String, keys: String) {
    let board = page(world).board();
    let sprint = board.active_sprint().expect("an active sprint");
    assert_eq!(sprint.name, name);
    let shown: Vec<_> = board
        .issues()
        .iter()
        .filter(|issue| board.shows(issue))
        .map(|issue| issue.key.as_str())
        .collect();
    assert_eq!(shown.join(", "), keys);
}
