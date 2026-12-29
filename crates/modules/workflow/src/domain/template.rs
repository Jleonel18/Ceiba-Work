use ceiba_kernel::Language;

use super::status::StatusCategory;

/// The template a project was created from, as this module needs it: the
/// projects module keeps its own and `ProjectCreated` carries it; the
/// composition root translates one into the other (D24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkflowTemplate {
    Scrum,
    Kanban,
    BugTracking,
}

impl WorkflowTemplate {
    /// The initial statuses, in order, named in `language` (D37, D83), with
    /// the position of the default done status among them.
    pub fn statuses(self, language: Language) -> (Vec<(&'static str, StatusCategory)>, usize) {
        use StatusCategory::{Done, InProgress, ToDo};
        match (self, language) {
            (Self::Scrum, Language::Spanish) => (
                vec![
                    ("Por hacer", ToDo),
                    ("En curso", InProgress),
                    ("Hecho", Done),
                ],
                2,
            ),
            (Self::Scrum, Language::English) => (
                vec![("To do", ToDo), ("In progress", InProgress), ("Done", Done)],
                2,
            ),
            (Self::Kanban, Language::Spanish) => (
                vec![
                    ("Pendiente", ToDo),
                    ("Listo para empezar", ToDo),
                    ("En curso", InProgress),
                    ("En revisión", InProgress),
                    ("Hecho", Done),
                ],
                4,
            ),
            (Self::Kanban, Language::English) => (
                vec![
                    ("Pending", ToDo),
                    ("Ready to start", ToDo),
                    ("In progress", InProgress),
                    ("In review", InProgress),
                    ("Done", Done),
                ],
                4,
            ),
            (Self::BugTracking, Language::Spanish) => (
                vec![
                    ("Nuevo", ToDo),
                    ("Confirmado", ToDo),
                    ("En curso", InProgress),
                    ("Por verificar", InProgress),
                    ("Resuelto", Done),
                    ("Descartado", Done),
                ],
                4,
            ),
            (Self::BugTracking, Language::English) => (
                vec![
                    ("New", ToDo),
                    ("Confirmed", ToDo),
                    ("In progress", InProgress),
                    ("To verify", InProgress),
                    ("Resolved", Done),
                    ("Discarded", Done),
                ],
                4,
            ),
        }
    }

    /// The mode of the board the template starts with: continuous for
    /// Kanban, by sprints for the others (E5-3, D100). The admin of the
    /// project changes it afterwards.
    pub fn board_mode(self) -> BoardMode {
        match self {
            Self::Kanban => BoardMode::Kanban,
            Self::Scrum | Self::BugTracking => BoardMode::Sprint,
        }
    }
}

/// How the board of a project works (E5-3, D100).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoardMode {
    /// Worked by sprints.
    Sprint,
    /// Continuous: no sprint is started.
    Kanban,
}
