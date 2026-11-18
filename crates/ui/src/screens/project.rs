//! The screen of one project. For now only its key and name, with a way
//! back to «Mis proyectos»; the board comes with S4 (D32).

use crate::gateway::{OpenedProject, ProjectId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectView {
    Loading(ProjectId),
    Loaded(OpenedProject),
    /// It does not exist, or the person is not a member (D24).
    NotFound,
    /// No answer; it can be retried.
    Failed(ProjectId),
}
