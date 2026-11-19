//! Identifiers of what this module refers to but does not own. Projects
//! belong to the projects module, and accounts and organizations to the
//! identity module, whose domains this module never imports: here they are
//! only their identifiers.

use ceiba_kernel::Id;

/// Identifier of a project of the projects module: the one a
/// [`crate::domain::Workflow`] belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectId(Id);

impl ProjectId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// Identifier of an organization of the identity module, the one the
/// project belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OrganizationId(Id);

impl OrganizationId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// Identifier of an account of the identity module: the actor of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId(Id);

impl AccountId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}
