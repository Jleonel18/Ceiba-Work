//! What this module refers to but does not own. Projects belong to the
//! projects module, statuses to the workflow module, sprints to the
//! planning module, and accounts and
//! organizations to the identity module, whose domains this module never
//! imports: here they are only their identifiers, and the few values it
//! shows (D40).

use std::fmt;

use ceiba_kernel::Id;

macro_rules! reference {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Id);

        impl $name {
            pub fn new(id: Id) -> Self {
                Self(id)
            }

            pub fn as_id(&self) -> Id {
                self.0
            }
        }
    };
}

reference!(
    /// Identifier of a project of the projects module: the one an issue
    /// belongs to.
    ProjectId
);
reference!(
    /// Identifier of an organization of the identity module, the one the
    /// project belongs to.
    OrganizationId
);
reference!(
    /// Identifier of an account of the identity module: who created an
    /// issue, its reporter.
    AccountId
);
reference!(
    /// Identifier of a status of the workflow module. An issue keeps only
    /// the identifier of its status (D40).
    StatusId
);
reference!(
    /// Identifier of a sprint of the planning module. An issue keeps only
    /// the identifier of its sprint (E6-2, D55).
    SprintId
);
reference!(
    /// Identifier of a version in the planning module (E7-1, D84).
    VersionId
);

/// The key of a project as the projects module keeps it (`PC`), the prefix
/// of its issue keys. Its rules are that module's business: here it is
/// only shown.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProjectKey(String);

impl ProjectKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProjectKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A status of the workflow of a project, as the workflow module answers
/// it: its identifier and its name when it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub id: StatusId,
    pub name: String,
}
