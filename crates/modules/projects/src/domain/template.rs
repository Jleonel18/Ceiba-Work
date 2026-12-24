/// The template a project is created from (E2-1, E2-7). It only decides the
/// initial configuration; afterwards the project is edited freely.
///
/// Each module derives its own part of that configuration from the
/// template it reads in `ProjectCreated`, because no module imports the
/// domain of another (D24): workflow, the initial statuses (D83). The board
/// and the types of issue are the same with all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectTemplate {
    Scrum,
    Kanban,
    BugTracking,
}
