use super::ports::{OrganizationRepository, StorageError};

/// What anyone may know about the server before signing in (D36).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerStatus {
    /// Whether the server already has an organization. While it has none,
    /// the interface takes every visitor to found it (E1-1).
    pub founded: bool,
}

/// Use case: anyone, without a session, asks whether the server already
/// has an organization. It tells nothing about who is in it.
pub struct ViewServerStatus<'a, O> {
    organizations: &'a O,
}

impl<'a, O: OrganizationRepository> ViewServerStatus<'a, O> {
    pub fn new(organizations: &'a O) -> Self {
        Self { organizations }
    }

    pub async fn execute(&self) -> Result<ServerStatus, StorageError> {
        let founded = self.organizations.has_any().await?;
        Ok(ServerStatus { founded })
    }
}
