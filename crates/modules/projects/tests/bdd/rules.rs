//! Steps of the rules of a project (E2-6, D86).

use ceiba_projects::application::{ChangeProjectRules, ChangeProjectRulesCommand};
use ceiba_projects::domain::ProjectRules;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::steps::{account, project_with_key};
use crate::{MemberRejection, ProjectsWorld};

const PARALLEL: ProjectRules = ProjectRules {
    parallel_sprints: true,
    delete_with_subtasks: true,
    release_with_open_issues: true,
};

fn rules_of(step: &Step) -> ProjectRules {
    let table = step.table.as_ref().expect("a table");
    let value = |rule: &str| {
        let row = table.rows.iter().find(|row| row[0] == rule);
        match row.unwrap_or_else(|| panic!("no rule {rule:?}"))[1].as_str() {
            "sí" => true,
            "no" => false,
            other => panic!("unknown value {other:?}"),
        }
    };
    ProjectRules {
        parallel_sprints: value("sprints en paralelo"),
        delete_with_subtasks: value("borrar con subtareas"),
        release_with_open_issues: value("publicar con tareas abiertas"),
    }
}

async fn change(
    world: &mut ProjectsWorld,
    username: &str,
    key: &str,
    rules: ProjectRules,
    revision: Option<u32>,
) -> Result<(), MemberRejection> {
    let actor = account(world, username);
    let project = project_with_key(world, key).await;
    ChangeProjectRules::new(
        &world.projects,
        &world.organization_access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        project.organization_id(),
        project.id(),
        ChangeProjectRulesCommand {
            rules,
            revision: revision.unwrap_or_else(|| project.revision()),
        },
    )
    .await
    .map(|_| ())
    .map_err(MemberRejection::from)
}

#[when(expr = "{string} cambia las reglas del proyecto {string} a:")]
async fn changes(world: &mut ProjectsWorld, username: String, key: String, step: &Step) {
    let result = change(world, &username, &key, rules_of(step), None).await;
    world.member_operation = Some(result);
}

#[given(expr = "que {string} permitió los sprints en paralelo en el proyecto {string}")]
async fn allowed(world: &mut ProjectsWorld, username: String, key: String) {
    change(world, &username, &key, PARALLEL, None)
        .await
        .unwrap();
}

#[when(expr = "{string} permite los sprints en paralelo en el proyecto {string}")]
async fn allows(world: &mut ProjectsWorld, username: String, key: String) {
    let result = change(world, &username, &key, PARALLEL, None).await;
    world.member_operation = Some(result);
}

#[when(expr = "{string} cambia las reglas del proyecto {string} con la revisión {int}")]
async fn changes_from(world: &mut ProjectsWorld, username: String, key: String, revision: u32) {
    let rules = ProjectRules::default();
    let result = change(world, &username, &key, rules, Some(revision)).await;
    world.member_operation = Some(result);
}

#[then(expr = "las reglas del proyecto {string} son:")]
async fn rules_are(world: &mut ProjectsWorld, key: String, step: &Step) {
    let project = project_with_key(world, &key).await;
    assert_eq!(project.rules(), rules_of(step));
}
