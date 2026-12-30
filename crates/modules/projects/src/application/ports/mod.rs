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
    AccountId, Membership, MembershipChange, OrganizationId, OrganizationStanding, Project,
    ProjectCode, ProjectEvent, ProjectId, ProjectKey,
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
    /// The creator's membership does not count under this module's copy of
    /// the organization ([`OrganizationStanding`]): it may not work there,
    /// or not within the admission it was granted in. Nothing was saved.
    NotInOrganization,
    /// Another project of the server already has that code (E3-5), so
    /// nothing was saved: generate another one.
    CodeTaken,
}

/// What happened when trying to save a new code of a project (E3-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveCodeOutcome {
    Saved,
    /// The members of the project, or its code, changed since it was read:
    /// nothing was saved.
    Stale,
    /// Another project of the server already has that code: nothing was
    /// saved; generate another one.
    CodeTaken,
    /// The membership the actor was authorized with no longer counts under
    /// this module's copy: it was expelled, or readmitted, after the use
    /// case checked it. Nothing was saved.
    AuthorityLost,
}

/// What happened when trying to save new details of a project (E2-4), or
/// its rules (E2-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveDetailsOutcome {
    Saved,
    /// The project, or its members, changed since it was read, or it was
    /// deleted: nothing was saved.
    Stale,
    /// Another project of the organization has that key, now or as an
    /// alias: nothing was saved.
    KeyTaken,
    /// The membership the actor was authorized with no longer counts under
    /// this module's copy: it was expelled, or readmitted, after the use
    /// case checked it. Nothing was saved.
    AuthorityLost,
}

/// What happened when trying to delete a project (E2-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteProjectOutcome {
    Deleted,
    /// The project, or its members, changed since it was read, or it was
    /// already deleted: nothing changed.
    Stale,
    /// As in [`SaveDetailsOutcome::AuthorityLost`]: nothing changed.
    AuthorityLost,
}

/// What happened when trying to save a change of the members of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveMembersOutcome {
    Saved,
    /// The members changed since the project was read, the admission of
    /// someone [`MembershipChange::Added`] changed, or someone
    /// [`MembershipChange::RoleChanged`] no longer counts under this
    /// module's copy (expelled, or readmitted, after the decision), so
    /// nothing was saved: read them again and decide again.
    Stale,
    /// Someone [`MembershipChange::Added`] may not work in the project's
    /// organization, as this module's copy says, so nothing was saved.
    NotInOrganization,
    /// Someone [`MembershipChange::Revoked`] still counts under this
    /// module's copy (it may work in the organization within the admission
    /// it was granted in), so nothing was saved.
    StillValid,
    /// The membership the actor was authorized with no longer counts under
    /// this module's copy: it was expelled, or readmitted, after the use
    /// case checked it. Nothing was saved.
    AuthorityLost,
    /// The changes take away an admin and no admin left counts under this
    /// module's copy ([`crate::domain::keeps_an_admin`]): another admin was
    /// expelled or readmitted after the decision. Nothing was saved.
    LastAdmin,
}

/// Persistence of projects and their memberships.
pub trait ProjectRepository {
    /// Saves a new project together with the membership of its creator and
    /// the events, in one transaction: either all of it is stored or
    /// nothing is.
    ///
    /// A key belongs to one project of an organization (D24): a key that
    /// another project of the same organization has, or had (E2-4), gets
    /// [`CreateProjectOutcome::KeyTaken`] and nothing is stored, while
    /// another organization may have it. The check and the save are one
    /// atomic operation: when several projects with the same key are saved
    /// at the same time in one organization, exactly one gets
    /// [`CreateProjectOutcome::Saved`].
    ///
    /// In the same atomic operation it checks that the creator's membership
    /// counts under this module's copy of the organization, or the answer
    /// is [`CreateProjectOutcome::NotInOrganization`] and nothing is stored.
    ///
    /// A code belongs to one project of the whole server (E3-5): a code that
    /// another project has gets [`CreateProjectOutcome::CodeTaken`] and
    /// nothing is stored, checked in the same atomic operation. The key is
    /// checked first.
    ///
    /// A membership of another project, or one whose role is not
    /// [`crate::domain::Role::Admin`], is an error and stores nothing: a project is never
    /// born without an admin (E3-3).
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

    /// The project of the organization with this key, whether it is the one
    /// it has or one it had before (E2-4).
    fn find_by_key(
        &self,
        organization: OrganizationId,
        key: &ProjectKey,
    ) -> impl Future<Output = Result<Option<Project>, StorageError>> + Send;

    /// The project with this code, in any organization (E3-5).
    fn find_by_code(
        &self,
        code: &ProjectCode,
    ) -> impl Future<Output = Result<Option<Project>, StorageError>> + Send;

    /// Whether an admin of the project removed the account from it
    /// ([`MembershipChange::RemovedByAdmin`]) and nobody added it again
    /// since: then its code does not let the account in (E3-5, D33).
    fn was_removed_by_admin(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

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

    /// Every project of the organization, each with all its memberships,
    /// whether they count or not, in no particular order (E3-4). A project
    /// with no membership at all is there too, with none.
    fn find_projects_of_organization(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Vec<(Project, Vec<Membership>)>, StorageError>> + Send;

    /// Saves a change of the members of a project that is already stored
    /// (E3-1, E3-2, D25): the memberships to add, change or delete, the project's
    /// new members revision and update instant, and the events, in one
    /// transaction.
    ///
    /// Optimistic locking: it is only saved when the stored project is
    /// exactly one members revision behind `project`; otherwise the answer
    /// is [`SaveMembersOutcome::Stale`] and nothing is stored. The check and
    /// the save are one atomic operation: of two saves of the same members
    /// revision at the same time, exactly one gets
    /// [`SaveMembersOutcome::Saved`]. Nothing else of the project is saved.
    ///
    /// In the same atomic operation it checks this module's copy of who may
    /// work in the project's organization ([`OrganizationStanding`]): every
    /// [`MembershipChange::Added`] membership must count under it
    /// ([`Membership::is_valid_under`]), or the answer is
    /// [`SaveMembersOutcome::NotInOrganization`] when the account may not
    /// work there and [`SaveMembersOutcome::Stale`] when its admission
    /// changed; every [`MembershipChange::Revoked`] one must not count, or
    /// the answer is [`SaveMembersOutcome::StillValid`]; and every
    /// [`MembershipChange::RoleChanged`] one must still count, or the answer
    /// is [`SaveMembersOutcome::Stale`] (E3-2): a membership that stopped
    /// counting after the decision has to be added again, never given a
    /// role. Either way nothing is stored. Saving a standing ([`Self::save_standing`]) and saving
    /// members never overlap: one sees the other whole or not at all (D25).
    ///
    /// In the same atomic operation it also applies
    /// [`crate::domain::keeps_an_admin`] to the stored memberships and the
    /// stored copy: changes that take away an admin are only saved if an
    /// admin who counts is left, or the answer is
    /// [`SaveMembersOutcome::LastAdmin`].
    ///
    /// `authority` is the membership of the project the actor was
    /// authorized with, if a person acts (a reaction to an event has none).
    /// In the same atomic operation it must still count under the copy, or
    /// the answer is [`SaveMembersOutcome::AuthorityLost`] and nothing is
    /// stored: whoever loses access to the organization while a change is
    /// in flight cannot complete it. The members revision already ensures it
    /// was not changed since it was read. A membership of another project
    /// is an error.
    ///
    /// A change of a membership of another project is an error and stores
    /// nothing.
    ///
    /// A [`MembershipChange::RemovedByAdmin`] membership is deleted and its
    /// account remembered as removed by an admin, until a
    /// [`MembershipChange::Added`] one of the same account and project
    /// forgets it ([`Self::was_removed_by_admin`], E3-5).
    fn save_members(
        &self,
        project: &Project,
        changes: &[MembershipChange],
        events: &[ProjectEvent],
        authority: Option<&Membership>,
    ) -> impl Future<Output = Result<SaveMembersOutcome, StorageError>> + Send;

    /// Saves the new code of a project that is already stored (E3-5): the
    /// code, the members revision, the update instant and the events, in one
    /// transaction. Nothing else of the project is saved.
    ///
    /// Optimistic locking, as in [`Self::save_members`]: only when the stored
    /// project is exactly one members revision behind `project`, or the
    /// answer is [`SaveCodeOutcome::Stale`]. A code that another project of
    /// the server has gets [`SaveCodeOutcome::CodeTaken`]. `authority` is the
    /// membership of the project the actor was authorized with, which must
    /// still count under this module's copy, or the answer is
    /// [`SaveCodeOutcome::AuthorityLost`]. All of it is checked in the same
    /// atomic operation as the save, and nothing is stored unless the answer
    /// is [`SaveCodeOutcome::Saved`]. A membership of another project is an
    /// error.
    fn save_code(
        &self,
        project: &Project,
        events: &[ProjectEvent],
        authority: &Membership,
    ) -> impl Future<Output = Result<SaveCodeOutcome, StorageError>> + Send;

    /// Saves the new key, name, description and rules of a project that is
    /// already stored (E2-4, E2-6), with its revision, its update instant and the events,
    /// in one transaction. Nothing else of the project is saved.
    ///
    /// The key it had stays its own as an alias (D10): [`Self::find_by_key`]
    /// still finds it with it, no other project of the organization may have
    /// it, and the project itself may take it back.
    ///
    /// Optimistic locking: only when the stored project is exactly one
    /// revision behind `project` and has its same members revision, or the
    /// answer is [`SaveDetailsOutcome::Stale`]; the second one ensures that
    /// the actor is still what it was authorized as. `authority` is as in
    /// [`Self::save_code`]. All of it is checked in the same atomic
    /// operation as the save, and nothing is stored unless the answer is
    /// [`SaveDetailsOutcome::Saved`]. A membership of another project is an
    /// error.
    fn save_details(
        &self,
        project: &Project,
        events: &[ProjectEvent],
        authority: &Membership,
    ) -> impl Future<Output = Result<SaveDetailsOutcome, StorageError>> + Send;

    /// Takes out `project`, as it was read, with its memberships, its keys
    /// and its code, and stores the event, in one transaction (E2-3). From
    /// then on no read of this port finds it, its keys and its code are
    /// free, and nobody is a member of it. What was deleted, when and by
    /// whom is kept apart.
    ///
    /// Only when the stored project has the revision and the members
    /// revision of `project`, or the answer is
    /// [`DeleteProjectOutcome::Stale`]. `authority` is as in
    /// [`Self::save_details`].
    fn delete(
        &self,
        project: &Project,
        event: &ProjectEvent,
        authority: &Membership,
    ) -> impl Future<Output = Result<DeleteProjectOutcome, StorageError>> + Send;

    /// Stores this module's copy of whether an account may work in an
    /// organization (D25), only if it [supersedes](OrganizationStanding::supersedes)
    /// the stored one, or none is stored: an answer that arrives late never
    /// overwrites a newer one. The check and the save are one atomic
    /// operation, and they never overlap a [`Self::save_members`].
    fn save_standing(
        &self,
        standing: &OrganizationStanding,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;

    /// The stored copy of whether `account` may work in `organization`, if
    /// any.
    fn find_standing(
        &self,
        organization: OrganizationId,
        account: AccountId,
    ) -> impl Future<Output = Result<Option<OrganizationStanding>, StorageError>> + Send;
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

    /// Whether `actor` may see every project of `organization` and become an
    /// admin of any of them (E3-4): `OrganizationAction::AdministerProjects`
    /// in the identity module.
    fn may_administer_projects(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// The standing of `account` in `organization` as the identity module
    /// stores it now: whether it may work there and the revision of its
    /// membership (identity's `FindMemberStanding`), or
    /// [`OrganizationStanding::outsider`] when it is not a member. This
    /// module keeps the answer as its own copy (D25). It reflects what is
    /// already stored: after an expulsion is saved, the next answer sees it.
    fn standing(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<OrganizationStanding, StorageError>> + Send;

    /// The Owner of `organization`, who becomes the admin of a project
    /// whose only admin was expelled (D25): identity's
    /// `FindOrganizationOwner`. `None` when the organization does not exist.
    fn owner_of(
        &self,
        organization: OrganizationId,
    ) -> impl Future<Output = Result<Option<AccountId>, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event: other modules,
/// automation, real time and plugins.
pub trait EventPublisher {
    fn publish(&self, event: ProjectEvent)
    -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Failure of the source of randomness behind [`ProjectCodeGenerator`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeGenerationError {
    pub message: String,
}

/// Creates the code of a project (E3-5, D33): random, with the same format
/// as the team code of an organization. Whether it is unique in the server
/// is checked when it is saved.
pub trait ProjectCodeGenerator {
    fn generate(&self) -> Result<ProjectCode, CodeGenerationError>;
}
