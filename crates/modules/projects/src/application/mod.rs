//! Application layer of the projects module: one use case per user story
//! action (input ports) plus the output ports they need.
//!
//! Authorization happens here. Organizations belong to the identity
//! module, so whether an actor may do something in one is asked through
//! the [`ports::OrganizationAccess`] port, which the composition root
//! implements with identity's `CheckOrganizationPermission` and
//! `FindMemberStanding` (D24, D25). A project membership only counts while
//! its account may work in the organization within the admission it was
//! granted in (`Membership::is_valid_under`); what its role may do there is
//! asked to `Role::allows`. Every use case that acts on a project
//! authorizes through one function (`authorization::authorize`), and the
//! other modules ask the same through [`CheckProjectPermission`] (D26).

mod administer_projects;
mod authorization;
mod check_project_permission;
mod create_project;
mod delete_project;
mod edit_project;
mod find_project;
mod list_my_projects;
mod list_project_members;
mod manage_members;
mod open_project;
pub mod ports;
mod project_code;
mod project_rules;
mod standing;

pub use administer_projects::{
    BecomeProjectAdmin, BecomeProjectAdminError, ListOrganizationProjects,
    ListOrganizationProjectsError, OrganizationProject,
};
pub use check_project_permission::{CheckProjectPermission, ProjectPermission};
pub use create_project::{CreateProject, CreateProjectCommand, CreateProjectError};
pub use delete_project::{DeleteProject, DeleteProjectError};
pub use edit_project::{EditProject, EditProjectCommand, EditProjectError};
pub use find_project::FindProject;
pub use list_my_projects::{ListMyProjects, ListMyProjectsError, ProjectSummary};
pub use list_project_members::{ListProjectMembers, ListProjectMembersError, ProjectMember};
pub use manage_members::{
    AddProjectMember, AddProjectMemberError, ChangeProjectMemberRole, ChangeProjectMemberRoleError,
    CoverDeactivatedMember, CoverDeactivatedMemberError, RefreshOrganizationStanding,
    RemoveFromOrganizationProjects, RemoveFromOrganizationProjectsError, RemoveProjectMember,
    RemoveProjectMemberError,
};
pub use open_project::{OpenProject, OpenProjectError, OpenedProject};
pub use project_code::{
    JoinProjectWithCode, JoinProjectWithCodeError, RegenerateProjectCode,
    RegenerateProjectCodeError, ViewProjectCode, ViewProjectCodeError,
};
pub use project_rules::{
    ChangeProjectRules, ChangeProjectRulesCommand, ChangeProjectRulesError, FindProjectRules,
};
