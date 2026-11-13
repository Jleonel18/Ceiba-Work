//! Identifiers of what this module refers to but does not own. Accounts and
//! organizations belong to the identity module, whose domain this module
//! never imports: here they are only their identifiers.

use ceiba_kernel::Id;

/// Identifier of an account of the identity module: the actor of a use
/// case, or the account of a [`crate::domain::Membership`].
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

/// Identifier of an organization of the identity module, the one a
/// [`crate::domain::Project`] belongs to.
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
