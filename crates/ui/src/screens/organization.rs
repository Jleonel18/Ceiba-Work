//! The tab «Organización» (E1-5 to E1-8): its people, the team code, the
//! one-time codes, expelling and readmitting, as approved in
//! `docs/mockups/organizacion.html` (D36).

use crate::app::Ticket;
use crate::gateway::{Failure, IssuedResetCode, OrganizationMember, OrganizationRole, RequestId};
use crate::screens::account::Loadable;
use crate::screens::administration::{NamedProject, ProjectsSection};
use crate::screens::create::NameError;

/// Which people the table shows. Only those who may readmit see the
/// expelled ones; the API leaves them out for everyone else.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MemberFilter {
    #[default]
    Active,
    Expelled,
}

/// What a «Copiar» button copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyTarget {
    TeamCode,
    ProjectCode,
    ResetCode,
    /// How to connect an assistant with the token just created (E14-7).
    AssistantCommand,
    /// The code of a failure of the system (E19-3): the identifier of the
    /// request the notice that shows it carries.
    FailureCode(RequestId),
    /// The release notes open, as Markdown (E7-2).
    ReleaseNotes,
}

/// A notice above the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrganizationNotice {
    /// Readmitted: the person's name.
    Readmitted(String),
    /// The person now has this role (E18-4).
    RoleChanged {
        username: String,
        role: OrganizationRole,
    },
    /// The change of the person's role was refused.
    RoleRefused {
        username: String,
        refusal: RoleRefusal,
    },
    /// The organization has the name the person gave it (E18-8).
    Renamed,
    /// `changed_meanwhile`: the list was loaded again.
    ChangedMeanwhile,
    /// `not_allowed`: the role changed meanwhile; the page was loaded again.
    NotAllowed,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// Why the role of a person could not be changed (E18-4, D101).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleRefusal {
    /// `owner_deactivated`: nobody steps down meanwhile.
    OwnerDeactivated,
    /// `account_deactivated`.
    AccountDeactivated,
    /// `member_expelled`.
    MemberExpelled,
    /// `target_is_owner`.
    TargetIsOwner,
    /// `account_not_found`.
    AccountNotFound,
}

/// A change of role whose answer was lost: the next list of people says
/// whether it was made (D101).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnconfirmedRole {
    pub(crate) username: String,
    pub(crate) role: OrganizationRole,
    pub(crate) failure: Failure,
}

/// Why no one-time code was issued, said inside its dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetCodeNotice {
    /// `belongs_to_another_organization`.
    OtherOrganization,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// Why the organization was not renamed, said inside its window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameNotice {
    /// `changed_meanwhile`: with the name it has now, once it is known.
    ChangedMeanwhile(Option<String>),
    /// Anything else, explained by its kind (E19-3).
    Failed(Failure),
}

/// The window to change the name of the organization (E18-8, D108).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameForm {
    pub(crate) name: String,
    /// The name the person knows it has.
    pub(crate) seen: String,
    pub(crate) pending: Option<Ticket>,
    pub(crate) name_error: Option<NameError>,
    pub(crate) notice: Option<RenameNotice>,
}

impl RenameForm {
    pub(crate) fn of(name: String) -> Self {
        Self {
            seen: name.clone(),
            name,
            pending: None,
            name_error: None,
            notice: None,
        }
    }

    /// As written, with the spaces around it.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn name_error(&self) -> Option<NameError> {
        self.name_error
    }

    pub fn notice(&self) -> Option<&RenameNotice> {
        self.notice.as_ref()
    }
}

/// The dialog open on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrganizationDialog {
    /// Confirm the expulsion of a person.
    Expel {
        username: String,
        pending: Option<Ticket>,
    },
    /// Two steps: explain, then show the code once (E1-6).
    ResetCode {
        username: String,
        pending: Option<Ticket>,
        issued: Option<IssuedResetCode>,
        notice: Option<ResetCodeNotice>,
    },
    /// Confirm the new role of a person (E18-4).
    ChangeRole {
        username: String,
        role: OrganizationRole,
        pending: Option<Ticket>,
    },
    /// Confirm becoming an admin of a project (E3-4).
    AdministerProject {
        project: NamedProject,
        pending: Option<Ticket>,
    },
    /// Write a new name (E18-8).
    Rename(RenameForm),
    /// Confirm a new team code (E1-8).
    RegenerateTeamCode { pending: Option<Ticket> },
}

impl OrganizationDialog {
    pub fn is_sending(&self) -> bool {
        match self {
            Self::Rename(form) => form.is_sending(),
            Self::Expel { pending, .. }
            | Self::ResetCode { pending, .. }
            | Self::ChangeRole { pending, .. }
            | Self::AdministerProject { pending, .. }
            | Self::RegenerateTeamCode { pending } => pending.is_some(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationPage {
    /// The person looking, and whether they manage the people.
    pub(crate) me: String,
    pub(crate) role: OrganizationRole,
    pub(crate) members: Loadable<Vec<OrganizationMember>>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) filter: MemberFilter,
    pub(crate) team_code: Option<String>,
    pub(crate) code_loading: Option<Ticket>,
    /// The team code could not be loaded; it can be retried.
    pub(crate) code_failed: bool,
    pub(crate) copied: Option<CopyTarget>,
    pub(crate) dialog: Option<OrganizationDialog>,
    pub(crate) notice: Option<OrganizationNotice>,
    pub(crate) readmitting: Option<(Ticket, String)>,
    pub(crate) unconfirmed: Option<UnconfirmedRole>,
    /// Every project of the organization (E3-4). Only shown and loaded for
    /// those who manage.
    pub(crate) projects: ProjectsSection,
}

impl OrganizationPage {
    pub(crate) fn new(me: String, role: OrganizationRole) -> Self {
        Self {
            me,
            role,
            members: Loadable::Loading,
            loading: None,
            filter: MemberFilter::Active,
            team_code: None,
            code_loading: None,
            code_failed: false,
            copied: None,
            dialog: None,
            notice: None,
            readmitting: None,
            unconfirmed: None,
            projects: ProjectsSection::new(),
        }
    }

    pub fn members(&self) -> &Loadable<Vec<OrganizationMember>> {
        &self.members
    }

    /// The people of the chosen filter: the owner, the admins and the
    /// members, each by name. The API gives them in no particular order.
    pub fn visible(&self) -> Vec<&OrganizationMember> {
        let expelled = self.filter == MemberFilter::Expelled;
        let mut visible: Vec<&OrganizationMember> = self
            .members
            .loaded()
            .map(|members| {
                members
                    .iter()
                    .filter(|member| member.expelled == expelled)
                    .collect()
            })
            .unwrap_or_default();
        visible.sort_by(|a, b| {
            rank(a.role)
                .cmp(&rank(b.role))
                .then_with(|| a.username.cmp(&b.username))
        });
        visible
    }

    /// How many people each filter has.
    pub fn counts(&self) -> (usize, usize) {
        let members = self.members.loaded().map(Vec::as_slice).unwrap_or_default();
        let expelled = members.iter().filter(|member| member.expelled).count();
        (members.len() - expelled, expelled)
    }

    pub fn filter(&self) -> MemberFilter {
        self.filter
    }

    /// Whether the person looking manages the people: they see the team
    /// code, the filter and the actions of the rows.
    pub fn manages(&self) -> bool {
        self.role.manages_members()
    }

    /// The projects of the organization, if the person looking administers
    /// them (E3-4).
    pub fn projects(&self) -> Option<&ProjectsSection> {
        self.manages().then_some(&self.projects)
    }

    /// The role of the person looking, as the list of people last said it.
    pub fn role(&self) -> OrganizationRole {
        self.role
    }

    pub fn me(&self) -> &str {
        &self.me
    }

    /// Whether the person looking has actions on the person of a row (a
    /// one-time code, expelling, readmitting, the role): only for those who
    /// manage, never on the owner's row nor on one's own (D36). Stepping
    /// down on one's own row is told by [`Self::role_offer`] alone.
    pub fn has_actions(&self, member: &OrganizationMember) -> bool {
        self.manages() && member.username != self.me && member.role != OrganizationRole::Owner
    }

    /// The role the person's row offers to give them (E18-4, D101): the
    /// other one for someone else, and «member» on the own row of an admin,
    /// who may step down. None for the owner nor for someone expelled; nor
    /// is someone who deactivated their account appointed (E1-10).
    pub fn role_offer(&self, member: &OrganizationMember) -> Option<OrganizationRole> {
        let own = member.username == self.me;
        if member.expelled || !(own && self.manages() || self.has_actions(member)) {
            return None;
        }
        match member.role {
            OrganizationRole::Owner => None,
            OrganizationRole::Admin => Some(OrganizationRole::Member),
            OrganizationRole::Member => (!own && member.active).then_some(OrganizationRole::Admin),
        }
    }

    /// Whether the person's row offers a one-time code: not to someone who
    /// deactivated their account, since only they reactivate it (E1-10).
    pub fn offers_reset_code(&self, member: &OrganizationMember) -> bool {
        self.has_actions(member) && member.active && !member.expelled
    }

    pub fn team_code(&self) -> Option<&str> {
        self.team_code.as_deref()
    }

    /// The team code could not be loaded: «Reintentar» asks for it again.
    pub fn code_failed(&self) -> bool {
        self.code_failed
    }

    pub fn copied(&self) -> Option<CopyTarget> {
        self.copied
    }

    pub fn dialog(&self) -> Option<&OrganizationDialog> {
        self.dialog.as_ref()
    }

    pub fn notice(&self) -> Option<&OrganizationNotice> {
        self.notice.as_ref()
    }

    /// The person being readmitted, while the answer is on its way.
    pub fn readmitting(&self) -> Option<&str> {
        self.readmitting
            .as_ref()
            .map(|(_, username)| username.as_str())
    }
}

fn rank(role: OrganizationRole) -> u8 {
    match role {
        OrganizationRole::Owner => 0,
        OrganizationRole::Admin => 1,
        OrganizationRole::Member => 2,
    }
}
