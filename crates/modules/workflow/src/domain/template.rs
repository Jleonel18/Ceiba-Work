use ceiba_kernel::Language;

use super::status::StatusCategory;

/// The template a project was created from, as this module needs it: the
/// projects module keeps its own and `ProjectCreated` carries it; the
/// composition root translates one into the other (D24).
///
/// The MVP only has Scrum (D23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkflowTemplate {
    Scrum,
}

impl WorkflowTemplate {
    /// The initial statuses, in order, named in `language` (D37), with the
    /// position of the default done status among them.
    pub fn statuses(self, language: Language) -> (Vec<(&'static str, StatusCategory)>, usize) {
        match (self, language) {
            (Self::Scrum, Language::Spanish) => (
                vec![
                    ("Por hacer", StatusCategory::ToDo),
                    ("En curso", StatusCategory::InProgress),
                    ("Hecho", StatusCategory::Done),
                ],
                2,
            ),
            (Self::Scrum, Language::English) => (
                vec![
                    ("To do", StatusCategory::ToDo),
                    ("In progress", StatusCategory::InProgress),
                    ("Done", StatusCategory::Done),
                ],
                2,
            ),
        }
    }

    /// The mode of the board the template starts with.
    pub fn board_mode(self) -> BoardMode {
        match self {
            Self::Scrum => BoardMode::Sprint,
        }
    }
}

/// How the board of a project works. Kanban comes with E5-3, after the MVP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoardMode {
    Sprint,
}
