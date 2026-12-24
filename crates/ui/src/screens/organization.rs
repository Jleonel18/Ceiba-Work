//! The tab «Organización» (E1-5 to E1-8): its people, the team code, the
//! one-time codes, expelling and readmitting, as approved in
//! `docs/mockups/organizacion.html` (D36).

use crate::app::Ticket;
use crate::gateway::{Failure, IssuedResetCode, OrganizationMember, OrganizationRole, RequestId};
use crate::screens::account::Loadable;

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
    /// `changed_meanwhile`: the list was loaded again.
    ChangedMeanwhile,
    /// `not_allowed`: the role changed meanwhile; the page was loaded again.
    NotAllowed,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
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
    /// Confirm a new team code (E1-8).
    RegenerateTeamCode { pending: Option<Ticket> },
}

impl OrganizationDialog {
    pub fn is_sending(&self) -> bool {
        match self {
            Self::Expel { pending, .. }
            | Self::ResetCode { pending, .. }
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

    pub fn me(&self) -> &str {
        &self.me
    }

    /// Whether a row has actions: only for those who manage, never on the
    /// owner's row nor on one's own (D36).
    pub fn has_actions(&self, member: &OrganizationMember) -> bool {
        self.manages() && member.username != self.me && member.role != OrganizationRole::Owner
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
