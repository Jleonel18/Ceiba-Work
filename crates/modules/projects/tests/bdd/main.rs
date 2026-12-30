//! Acceptance tests (BDD) of the projects module.
//!
//! Runs every Gherkin scenario under `tests/features/` against the use cases,
//! with in-memory adapters instead of a database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod administration;
mod rules;
mod steps;
mod support;

use std::collections::HashMap;

use ceiba_projects::application::{
    AddProjectMemberError, BecomeProjectAdminError, ChangeProjectMemberRoleError,
    ChangeProjectRulesError, CreateProjectError, DeleteProjectError, EditProjectError,
    JoinProjectWithCodeError, ListMyProjectsError, ListOrganizationProjectsError,
    ListProjectMembersError, OpenProjectError, OpenedProject, OrganizationProject, ProjectMember,
    ProjectPermission, ProjectSummary, RegenerateProjectCodeError, RemoveProjectMemberError,
    ViewProjectCodeError,
};
use ceiba_projects::domain::{AccountId, OrganizationId, ProjectCode};
use ceiba_projects::testing::InMemoryProjectRepository;
use cucumber::World;
use support::{
    FakeOrganizationAccess, FixedClock, QueuedIdGenerator, QueuedProjectCodeGenerator,
    RecordingEventPublisher,
};

/// State shared by the steps of one scenario. Cucumber builds a fresh one
/// per scenario, so scenarios never leak state into each other.
#[derive(Debug, Default, World)]
pub struct ProjectsWorld {
    pub projects: InMemoryProjectRepository,
    pub organization_access: FakeOrganizationAccess,
    pub events: RecordingEventPublisher,
    pub clock: FixedClock,
    pub ids: QueuedIdGenerator,
    pub codes: QueuedProjectCodeGenerator,
    /// The organizations of the scenario, by name.
    pub organizations: HashMap<String, OrganizationId>,
    /// The accounts of the scenario, by username.
    pub accounts: HashMap<String, AccountId>,
    /// Result of the last attempt to create a project.
    pub creation: Option<Result<(), CreateProjectError>>,
    /// Results of the creations attempted at the same time.
    pub simultaneous_creations: Vec<Result<(), CreateProjectError>>,
    /// Result of the last attempt to list one's projects (E2-2).
    pub project_list: Option<Result<Vec<ProjectSummary>, ListMyProjectsError>>,
    /// Result of the last attempt to list every project of an organization
    /// (E3-4).
    pub organization_projects:
        Option<Result<Vec<OrganizationProject>, ListOrganizationProjectsError>>,
    /// Result of the last attempt to open a project (E2-2).
    pub opened: Option<Result<OpenedProject, OpenProjectError>>,
    /// Result of the last attempt to list the members of a project (E3-1).
    pub member_list: Option<Result<Vec<ProjectMember>, ListProjectMembersError>>,
    /// Result of the last attempt to add or remove a member (E3-1), or to
    /// change its role (E3-2).
    pub member_operation: Option<Result<(), MemberRejection>>,
    /// Results of the member operations attempted at the same time.
    pub simultaneous_member_operations: Vec<Result<(), MemberRejection>>,
    /// The last answer of `CheckProjectPermission` (E3-3).
    pub permission: Option<ProjectPermission>,
    /// Result of the last attempt to see the code of a project (E3-5).
    pub code_query: Option<Result<ProjectCode, ViewProjectCodeError>>,
    /// The code the last accepted regeneration gave (E3-5).
    pub regenerated_code: Option<ProjectCode>,
    /// Result of the last attempt to join a project with its code (E3-5).
    pub joined: Option<Result<OpenedProject, MemberRejection>>,
}

/// Why adding, removing or changing the role of a member was refused,
/// whichever it was: the scenarios say «la operación se rechaza porque…»
/// for all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberRejection {
    NotAllowed,
    NotFound,
    NotInOrganization,
    AlreadyMember,
    /// E3-4: whoever administers the organization is already an admin.
    AlreadyAdmin,
    NotMember,
    SameRole,
    LastAdmin,
    Changed,
    /// E3-5: no project of the organization has that code.
    WrongCode,
    /// E3-5: an admin removed the person from the project.
    Removed,
    /// E2-4: the new details of the project.
    InvalidName,
    InvalidKey,
    InvalidDescription,
    KeyTaken,
}

impl From<BecomeProjectAdminError> for MemberRejection {
    fn from(error: BecomeProjectAdminError) -> Self {
        match error {
            BecomeProjectAdminError::NotAllowed => Self::NotAllowed,
            BecomeProjectAdminError::NotFound => Self::NotFound,
            BecomeProjectAdminError::AlreadyAdmin => Self::AlreadyAdmin,
            BecomeProjectAdminError::Changed => Self::Changed,
            BecomeProjectAdminError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<EditProjectError> for MemberRejection {
    fn from(error: EditProjectError) -> Self {
        match error {
            EditProjectError::NotAllowed => Self::NotAllowed,
            EditProjectError::NotFound => Self::NotFound,
            EditProjectError::Name(_) => Self::InvalidName,
            EditProjectError::Key(_) => Self::InvalidKey,
            EditProjectError::Description(_) => Self::InvalidDescription,
            EditProjectError::KeyTaken => Self::KeyTaken,
            EditProjectError::Changed => Self::Changed,
            EditProjectError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<ChangeProjectRulesError> for MemberRejection {
    fn from(error: ChangeProjectRulesError) -> Self {
        match error {
            ChangeProjectRulesError::NotAllowed => Self::NotAllowed,
            ChangeProjectRulesError::NotFound => Self::NotFound,
            ChangeProjectRulesError::Changed => Self::Changed,
            ChangeProjectRulesError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<DeleteProjectError> for MemberRejection {
    fn from(error: DeleteProjectError) -> Self {
        match error {
            DeleteProjectError::NotAllowed => Self::NotAllowed,
            DeleteProjectError::NotFound => Self::NotFound,
            DeleteProjectError::Changed => Self::Changed,
            DeleteProjectError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<AddProjectMemberError> for MemberRejection {
    fn from(error: AddProjectMemberError) -> Self {
        match error {
            AddProjectMemberError::NotAllowed => Self::NotAllowed,
            AddProjectMemberError::NotFound => Self::NotFound,
            AddProjectMemberError::NotInOrganization => Self::NotInOrganization,
            AddProjectMemberError::AlreadyMember => Self::AlreadyMember,
            AddProjectMemberError::Changed => Self::Changed,
            AddProjectMemberError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<RemoveProjectMemberError> for MemberRejection {
    fn from(error: RemoveProjectMemberError) -> Self {
        match error {
            RemoveProjectMemberError::NotAllowed => Self::NotAllowed,
            RemoveProjectMemberError::NotFound => Self::NotFound,
            RemoveProjectMemberError::NotMember => Self::NotMember,
            RemoveProjectMemberError::LastAdmin => Self::LastAdmin,
            RemoveProjectMemberError::Changed => Self::Changed,
            RemoveProjectMemberError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<ChangeProjectMemberRoleError> for MemberRejection {
    fn from(error: ChangeProjectMemberRoleError) -> Self {
        match error {
            ChangeProjectMemberRoleError::NotAllowed => Self::NotAllowed,
            ChangeProjectMemberRoleError::NotFound => Self::NotFound,
            ChangeProjectMemberRoleError::NotMember => Self::NotMember,
            ChangeProjectMemberRoleError::SameRole => Self::SameRole,
            ChangeProjectMemberRoleError::LastAdmin => Self::LastAdmin,
            ChangeProjectMemberRoleError::Changed => Self::Changed,
            ChangeProjectMemberRoleError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<RegenerateProjectCodeError> for MemberRejection {
    fn from(error: RegenerateProjectCodeError) -> Self {
        match error {
            RegenerateProjectCodeError::NotAllowed => Self::NotAllowed,
            RegenerateProjectCodeError::NotFound => Self::NotFound,
            RegenerateProjectCodeError::Changed => Self::Changed,
            RegenerateProjectCodeError::CodeGeneration(error) => {
                panic!("code generation failed: {error:?}")
            }
            RegenerateProjectCodeError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

impl From<JoinProjectWithCodeError> for MemberRejection {
    fn from(error: JoinProjectWithCodeError) -> Self {
        match error {
            JoinProjectWithCodeError::NotAllowed => Self::NotAllowed,
            JoinProjectWithCodeError::WrongCode => Self::WrongCode,
            JoinProjectWithCodeError::AlreadyMember => Self::AlreadyMember,
            JoinProjectWithCodeError::Removed => Self::Removed,
            JoinProjectWithCodeError::Changed => Self::Changed,
            JoinProjectWithCodeError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

fn main() {
    futures::executor::block_on(
        ProjectsWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features")),
    );
}
