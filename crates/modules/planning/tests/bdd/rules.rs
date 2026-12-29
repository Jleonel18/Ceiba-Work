//! Steps of the rules of a project in planning (E2-6, D86).

use std::collections::{HashMap, HashSet};

use ceiba_planning::application::ports::{
    OpenIssues, PlanningRules, ProjectRules, SprintBoard, SprintRepository as _, StorageError,
};
use ceiba_planning::domain::{ProjectId, SprintState, VersionId};
use cucumber::{given, then};

use crate::support::PlanningWorld;

const DEFAULT: PlanningRules = PlanningRules {
    parallel_sprints: false,
    release_with_open_issues: true,
};

/// The rules of the projects, and the versions with something open.
#[derive(Debug, Default)]
pub struct RulesState {
    changed: HashMap<ProjectId, PlanningRules>,
    open: HashSet<(ProjectId, VersionId)>,
    /// The projects whose board is continuous (E5-3).
    continuous: HashSet<ProjectId>,
}

impl RulesState {
    fn of_mut(&mut self, project: ProjectId) -> &mut PlanningRules {
        self.changed.entry(project).or_insert(DEFAULT)
    }
}

impl ProjectRules for RulesState {
    async fn of(&self, project: ProjectId) -> Result<PlanningRules, StorageError> {
        Ok(self.changed.get(&project).copied().unwrap_or(DEFAULT))
    }
}

impl SprintBoard for RulesState {
    async fn takes_sprints(&self, project: ProjectId) -> Result<bool, StorageError> {
        Ok(!self.continuous.contains(&project))
    }
}

impl OpenIssues for RulesState {
    async fn in_version(
        &self,
        project: ProjectId,
        version: VersionId,
    ) -> Result<bool, StorageError> {
        Ok(self.open.contains(&(project, version)))
    }
}

#[given(regex = r#"^que el proyecto "([^"]+)" (ya no )?permite sprints en paralelo$"#)]
async fn parallel(world: &mut PlanningWorld, key: String, no_longer: String) {
    let project = world.project(&key);
    world.rules.of_mut(project).parallel_sprints = no_longer.is_empty();
}

#[given(expr = "que el tablero del proyecto {string} es continuo")]
async fn continuous_board(world: &mut PlanningWorld, key: String) {
    let project = world.project(&key);
    world.rules.continuous.insert(project);
}

#[given(expr = "que el tablero del proyecto {string} vuelve a ser por sprints")]
async fn sprint_board_again(world: &mut PlanningWorld, key: String) {
    let project = world.project(&key);
    world.rules.continuous.remove(&project);
}

#[given(expr = "que el proyecto {string} no deja publicar con tareas abiertas")]
async fn no_open_releases(world: &mut PlanningWorld, key: String) {
    let project = world.project(&key);
    world.rules.of_mut(project).release_with_open_issues = false;
}

#[given(expr = "que la versión {string} tiene tareas abiertas")]
async fn has_open_issues(world: &mut PlanningWorld, name: String) {
    let project = world.project("PC");
    let version = world.versions.named(&name);
    world.rules.open.insert((project, version));
}

#[then(expr = "el proyecto {string} tiene {int} sprints activos")]
async fn active_sprints(world: &mut PlanningWorld, key: String, count: usize) {
    let sprints = world.sprints.list(world.project(&key)).await.unwrap();
    let active = sprints
        .iter()
        .filter(|sprint| sprint.state() == SprintState::Active)
        .count();
    assert_eq!(active, count);
}
