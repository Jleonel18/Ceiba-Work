//! What happened in a project, as its activity tells it (E10-2, D96).

use ceiba_kernel::{Id, Timestamp};

use super::references::{AccountId, IssueId};

/// The type of an issue, in the words of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssueType {
    Epic,
    Story,
    Task,
    Bug,
    Subtask,
}

/// The role of a person in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Admin,
    Member,
    ReadOnly,
}

/// The group of a status in the workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusGroup {
    ToDo,
    InProgress,
    Done,
}

/// How the board of a project works, as this module tells it (E5-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardMode {
    Sprint,
    Kanban,
}

/// The issue something happened to. Its key is that of the project, which
/// may have changed since, with this number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IssueRef {
    pub id: IssueId,
    pub number: u32,
}

/// What happened. Names are the ones things had then.
///
/// It leaves out what is not news for the project: the order of the issues,
/// who watches one, saved filters, and the steps between asking to remove a
/// status and removing it. It also leaves out what only the admins may see:
/// the code of the project, its repositories and its plugins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Happening {
    IssueCreated {
        issue: IssueRef,
        issue_type: IssueType,
        title: String,
    },
    IssueChanged {
        issue: IssueRef,
        /// The name of the field, such as `points`.
        field: String,
        /// Nothing in both for a field that keeps no values, the
        /// description (D45).
        old: Option<String>,
        new: Option<String>,
    },
    IssueMoved {
        issue: IssueRef,
        from: String,
        to: String,
    },
    IssueCommented {
        issue: IssueRef,
    },
    FileAttached {
        issue: IssueRef,
        file_name: String,
    },
    FileRemoved {
        issue: IssueRef,
        file_name: String,
    },
    IssueDeleted {
        issue: IssueRef,
        title: String,
    },
    SprintCreated {
        name: String,
    },
    SprintEdited {
        name: String,
    },
    SprintStarted {
        name: String,
    },
    SprintClosed {
        name: String,
    },
    VersionCreated {
        name: String,
    },
    VersionEdited {
        name: String,
    },
    VersionReleased {
        name: String,
    },
    StatusAdded {
        name: String,
    },
    StatusRenamed {
        from: String,
        to: String,
    },
    StatusRegrouped {
        name: String,
        group: StatusGroup,
    },
    StatusRemoved {
        name: String,
    },
    /// The board went from sprints to continuous, or back (E5-3, D100).
    BoardModeChanged {
        mode: BoardMode,
    },
    ProjectCreated,
    ProjectEdited,
    ProjectRulesChanged,
    MemberAdded {
        account: AccountId,
        role: Role,
    },
    MemberRoleChanged {
        account: AccountId,
        role: Role,
    },
    MemberRemoved {
        account: AccountId,
    },
}

impl Happening {
    /// The issue it is about, if it is about one.
    pub fn issue(&self) -> Option<IssueRef> {
        match self {
            Self::IssueCreated { issue, .. }
            | Self::IssueChanged { issue, .. }
            | Self::IssueMoved { issue, .. }
            | Self::IssueCommented { issue }
            | Self::FileAttached { issue, .. }
            | Self::FileRemoved { issue, .. }
            | Self::IssueDeleted { issue, .. } => Some(*issue),
            Self::SprintCreated { .. }
            | Self::SprintEdited { .. }
            | Self::SprintStarted { .. }
            | Self::SprintClosed { .. }
            | Self::VersionCreated { .. }
            | Self::VersionEdited { .. }
            | Self::VersionReleased { .. }
            | Self::StatusAdded { .. }
            | Self::StatusRenamed { .. }
            | Self::StatusRegrouped { .. }
            | Self::StatusRemoved { .. }
            | Self::BoardModeChanged { .. }
            | Self::ProjectCreated
            | Self::ProjectEdited
            | Self::ProjectRulesChanged
            | Self::MemberAdded { .. }
            | Self::MemberRoleChanged { .. }
            | Self::MemberRemoved { .. } => None,
        }
    }
}

/// One entry of the activity: who did what, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    /// The event it comes from, which is also the cursor of a page.
    pub id: Id,
    pub actor: AccountId,
    pub at: Timestamp,
    pub what: Happening,
}
