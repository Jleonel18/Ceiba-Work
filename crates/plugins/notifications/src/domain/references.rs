//! Identifiers of what the modules own.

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
    /// Identifier of an account in the identity module.
    AccountId
);
reference!(
    /// Identifier of an organization in the identity module.
    OrganizationId
);
reference!(
    /// Identifier of a project in the projects module.
    ProjectId
);
reference!(
    /// Identifier of an issue in the issues module.
    IssueId
);
reference!(
    /// Identifier of a comment in the issues module.
    CommentId
);
reference!(
    /// Identifier of a notification.
    NotificationId
);
