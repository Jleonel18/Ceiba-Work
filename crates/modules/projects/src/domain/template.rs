/// The template a project is created from (E2-1). It only decides the
/// initial configuration; afterwards the project is edited freely.
///
/// Each module derives its own part of that configuration from the
/// template it reads in `ProjectCreated`, because no module imports the
/// domain of another (D24). For Scrum:
///
/// - workflow: the statuses «Por hacer» (to do), «En curso» (in progress)
///   and «Hecho» (done), «Hecho» as the default done status, and a sprint
///   board with one column per status (E5-1, E5-3);
/// - issues: epics, stories, tasks, bugs and subtasks (E4-1).
///
/// The MVP only has Scrum (D23); Kanban and bug tracking come later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectTemplate {
    Scrum,
}
