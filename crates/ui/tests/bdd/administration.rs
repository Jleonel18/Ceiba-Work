//! Step definitions of administering any project (E3-4, D104).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{Failure, GatewayError, OrganizationProject, ProjectRole};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::administration::{AdministrationNotice, ProjectsSection};
use ceiba_ui::screens::organization::OrganizationDialog;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::screens::organization;
use crate::support::{Call, account_of, refusal};

fn section(world: &UiWorld) -> &ProjectsSection {
    organization(world).projects().expect("no projects section")
}

fn listed<'a>(world: &'a UiWorld, key: &str) -> &'a OrganizationProject {
    section(world)
        .projects()
        .loaded()
        .expect("the projects are not loaded")
        .iter()
        .find(|project| project.key == key)
        .unwrap_or_else(|| panic!("{key:?} is not listed"))
}

fn action(project: &OrganizationProject) -> &'static str {
    match project.role {
        Some(ProjectRole::Admin) => "Abrir",
        _ => "Administrar",
    }
}

// On the server.

#[given(expr = "que falla la siguiente consulta de los proyectos de la organización")]
fn next_load_fails(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::OrganizationProjects, GatewayError::Unreachable);
}

#[given(expr = "que el servidor responde al administrar un proyecto con el error {string}")]
fn refused(world: &mut UiWorld, code: String) {
    world
        .server
        .fail_next(Call::AdministerProject, refusal(code));
}

#[given(expr = "que el servidor no responde al administrar un proyecto")]
fn unanswered(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::AdministerProject, GatewayError::Unreachable);
}

#[given(expr = "que la respuesta al administrar un proyecto se pierde")]
fn answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::AdministerProject);
}

#[when(expr = "en el servidor {string} pasa a ser admin del proyecto {string}")]
fn becomes_admin_on_server(world: &mut UiWorld, username: String, key: String) {
    world.server.with_project(&key, |project| {
        project.members.insert(username, ProjectRole::Admin);
    });
}

#[then(expr = "{string} es admin del proyecto {string} en el servidor")]
fn is_admin_on_server(world: &mut UiWorld, username: String, key: String) {
    world.server.with_project(&key, |project| {
        assert_eq!(project.members.get(&username), Some(&ProjectRole::Admin));
    });
}

#[then(expr = "{string} no está en el proyecto {string} en el servidor")]
fn is_not_in_project(world: &mut UiWorld, username: String, key: String) {
    world.server.with_project(&key, |project| {
        assert!(!project.members.contains_key(&username));
    });
}

// What the person does.

#[when(expr = "pulsa «Administrar» en el proyecto {string}")]
async fn presses(world: &mut UiWorld, key: String) {
    let project = listed(world, &key);
    assert_eq!(action(project), "Administrar");
    let id = project.id.clone();
    world.send(Msg::AdministerProjectPressed(id)).await;
}

#[when(expr = "confirma administrar el proyecto")]
async fn confirms(world: &mut UiWorld) {
    world.send(Msg::DialogConfirmed).await;
}

#[when(expr = "pulsa «Reintentar» en los proyectos de la organización")]
async fn retries(world: &mut UiWorld) {
    world.send(Msg::RetryOrganizationProjectsPressed).await;
}

#[when(expr = "expulsa a {string}")]
async fn expels(world: &mut UiWorld, username: String) {
    world.send(Msg::ExpelPressed(username)).await;
    world.send(Msg::DialogConfirmed).await;
}

// What the person sees.

#[then(expr = "ve estos proyectos de la organización:")]
fn sees_projects(world: &mut UiWorld, step: &Step) {
    let table = step.table.as_ref().expect("a table of projects");
    let projects = section(world).projects().loaded().expect("not loaded");
    assert_eq!(projects.len(), table.rows.len() - 1, "{projects:?}");
    for (project, row) in projects.iter().zip(&table.rows[1..]) {
        assert_eq!(project.key, row[0]);
        assert_eq!(project.members.to_string(), row[1]);
        let admins: Vec<_> = row[2].split_whitespace().map(account_of).collect();
        assert_eq!(project.admins, admins);
        assert_eq!(action(project), row[3]);
    }
}

#[then(expr = "no ve los proyectos de la organización")]
fn sees_no_section(world: &mut UiWorld) {
    assert_eq!(organization(world).projects(), None);
}

#[then(expr = "no se piden los proyectos de la organización")]
fn none_asked(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::OrganizationProjects), 0);
}

#[then(expr = "los proyectos de la organización se vuelven a cargar")]
fn loaded_again(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::OrganizationProjects), 2);
}

#[then(expr = "ve que no se pudieron cargar los proyectos de la organización")]
fn load_failed(world: &mut UiWorld) {
    assert_eq!(*section(world).projects(), Loadable::Failed);
}

#[then(regex = r#"^el proyecto "([^"]*)" ofrece «(Abrir|Administrar)»$"#)]
fn offers(world: &mut UiWorld, key: String, expected: String) {
    assert_eq!(action(listed(world, &key)), expected);
}

#[then(expr = "ve el modal para administrar el proyecto {string}")]
fn dialog(world: &mut UiWorld, key: String) {
    match organization(world).dialog() {
        Some(OrganizationDialog::AdministerProject { project, .. }) => {
            assert_eq!(project.key, key);
        }
        other => panic!("expected the dialog to administer a project, got {other:?}"),
    }
}

#[then(expr = "ve el aviso de que ya es admin del proyecto {string}")]
fn notice_administers(world: &mut UiWorld, key: String) {
    match section(world).notice() {
        Some(AdministrationNotice::Administers(project)) => assert_eq!(project.key, key),
        other => panic!("expected to be told they are an admin, got {other:?}"),
    }
}

#[then(expr = "ve el aviso de los proyectos de que no hubo respuesta")]
fn notice_unreachable(world: &mut UiWorld) {
    assert_eq!(
        section(world).notice(),
        Some(&AdministrationNotice::Failed(Failure::Unreachable))
    );
}

#[then(expr = "ve el aviso {string} de los proyectos")]
fn notice_of_refusal(world: &mut UiWorld, code: String) {
    let notice = section(world).notice();
    match code.as_str() {
        "project_not_found" => {
            assert!(matches!(notice, Some(AdministrationNotice::NotFound(_))));
        }
        "changed_meanwhile" => {
            assert_eq!(notice, Some(&AdministrationNotice::ChangedMeanwhile));
        }
        other => panic!("unknown refusal {other:?}"),
    }
}

#[then(expr = "no se envía ninguna petición para administrar un proyecto")]
fn none_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::AdministerProject), 0);
}

#[then(expr = "se envía una sola petición para administrar un proyecto")]
fn one_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::AdministerProject), 1);
}
