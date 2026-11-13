//! Output ports of the projects module: traits the use cases depend on.
//!
//! Adapters implement them: in-memory ones for tests, SQL ones for
//! production, and the composition root bridges [`OrganizationAccess`] to
//! the identity module.
//!
//! I/O ports are asynchronous. They are declared as `fn -> impl Future + Send`
//! (implementors can simply write `async fn`) so the futures can run on a
//! multi-threaded server without an extra dependency.
//!
//! The clock and the identifier generator are ports too, but they are shared
//! by every module, so their traits live in the kernel.

use std::future::Future;

use crate::domain::{
    AccountId, Membership, OrganizationId, Project, ProjectEvent, ProjectId, ProjectKey,
};

/// Failure of the storage behind a port (database down, disk full...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What happened when trying to save a new project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateProjectOutcome {
    Saved,
    /// Another project of the organization already has that key, so
    /// nothing was saved.
    KeyTaken,
}

/// Persistence of projects and their memberships.
pub trait ProjectRepository {
    /// Saves a new project together with the membership of its creator and
    /// the events, in one transaction: either all of it is stored or
    /// nothing is.
    ///
    /// A key belongs to one project of an organization (D24): a key that
    /// another project of the same organization has gets
    /// [`CreateProjectOutcome::KeyTaken`] and nothing is stored, while
    /// another organization may have it. The check and the save are one
    /// atomic operation: when several projects with the same key are saved
    /// at the same time in one organization, exactly one gets
    /// [`CreateProjectOutcome::Saved`].
    ///
    /// A membership of another project is an error and stores nothing.
    fn save_new(
        &self,
        project: &Project,
        admin: &Membership,
        events: &[ProjectEvent],
    ) -> impl Future<Output = Result<CreateProjectOutcome, StorageError>> + Send;

    fn find_by_id(
        &self,
        id: ProjectId,
    ) -> impl Future<Output = Result<Option<Project>, StorageError>> + Send;

    /// The project of the organization with this key.
    fn find_by_key(
        &self,
        organization: OrganizationId,
        key: &ProjectKey,
    ) -> impl Future<Output = Result<Option<Project>, StorageError>> + Send;

    /// The membership of the account in the project, if it has one.
    fn find_membership(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> impl Future<Output = Result<Option<Membership>, StorageError>> + Send;

    /// Every membership of the project, in no particular order.
    fn find_memberships(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Vec<Membership>, StorageError>> + Send;

    /// The projects of the organization the account is a member of, each
    /// with the account's membership, in no particular order (E2-2).
    /// Projects of other organizations, and those the account is not a
    /// member of, are left out.
    fn find_projects_of_member(
        &self,
        organization: OrganizationId,
        account: AccountId,
    ) -> impl Future<Output = Result<Vec<(Project, Membership)>, StorageError>> + Send;
}

/// What an account may do in an organization. Organizations belong to the
/// identity module, so this module asks it through this port instead of
/// reading its members (D24). The composition root implements it with
/// identity's `CheckOrganizationPermission`.
///
/// Every answer is a plain `false` when the account may not, whatever the
/// reason (not a member, expelled, deactivated, no such organization).
pub trait OrganizationAccess {
    /// Whether `actor` may create projects in `organization` (E2-1):
    /// `OrganizationAction::CreateProjects` in the identity module.
    fn may_create_projects(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Whether `actor` may see, open and work in the projects of
    /// `organization` it is a member of (E2-2): `OrganizationAction::
    /// UseProjects` in the identity module. An expelled member keeps its
    /// project memberships, but this says no.
    fn may_use_projects(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event: other modules,
/// automation, real time and plugins.
pub trait EventPublisher {
    fn publish(&self, event: ProjectEvent)
    -> impl Future<Output = Result<(), StorageError>> + Send;
}
