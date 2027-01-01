use ceiba_kernel::{Id, Timestamp};

use super::account::AccountId;
use super::events::IdentityEvent;
use super::team_code::TeamCode;

/// Identifier of an [`Organization`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrganizationId(Id);

impl OrganizationId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// Reason why a text is not a valid [`OrganizationName`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationNameViolation {
    /// Nothing but spaces.
    Missing,
    TooLong,
    /// The NUL character, which not every storage engine can keep.
    InvalidCharacter,
}

/// Name of an organization, as people read it. Stored without the spaces
/// around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationName(String);

impl OrganizationName {
    /// Maximum number of characters, counted after trimming.
    pub const MAX_LENGTH: usize = 80;

    pub fn new(text: &str) -> Result<Self, OrganizationNameViolation> {
        let value = text.trim();
        if value.is_empty() {
            return Err(OrganizationNameViolation::Missing);
        }
        if value.chars().count() > Self::MAX_LENGTH {
            return Err(OrganizationNameViolation::TooLong);
        }
        if !ceiba_kernel::is_storable(value) {
            return Err(OrganizationNameViolation::InvalidCharacter);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Role of an account in an organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationRole {
    /// Full permissions; exactly one per organization.
    Owner,
    Admin,
    /// The base role: everyone who joins with the team code.
    Member,
}

/// Something a member may or may not do in their organization. Use cases
/// ask [`OrganizationRole::allows`] instead of comparing roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrganizationAction {
    /// See who belongs to the organization (E1-5).
    ViewMembers,
    /// See the email of every member, not only one's own (E1-5).
    ViewMemberEmails,
    /// See the team code, to share it (E1-2).
    ViewTeamCode,
    /// Issue a one-time code for a member to reset their password (E1-6).
    IssuePasswordReset,
    /// Expel a member and readmit them, and see who is expelled (E1-7).
    ExpelMembers,
    /// Appoint and remove admins (E18-4).
    ManageAdmins,
    /// Offer the ownership to another member and cancel the offer (E18-5).
    TransferOwnership,
    /// See the transfer of ownership one takes part in, and accept or reject
    /// the one offered to oneself (E18-5). Whether it was offered to the
    /// actor is the use case's to check.
    AnswerOwnershipTransfer,
    /// Replace the team code with a new one, so the previous one no longer
    /// admits anybody (E1-8).
    RegenerateTeamCode,
    /// Change the name of the organization (E18-8).
    Rename,
    /// Leave the organization on one's own (E18-9). That the Owner transfers
    /// the ownership first is [`OrganizationMember::leave`]'s to check.
    Leave,
    /// Create a project in the organization and become its admin (E2-1).
    /// The projects module asks through `CheckOrganizationPermission` (D24).
    CreateProjects,
    /// See and open the projects of the organization the account is a
    /// member of, and work in them as its project role allows (E2-2). The
    /// projects module asks through `CheckOrganizationPermission` (D24).
    UseProjects,
    /// See every project of the organization and become an admin of any of
    /// them, to rescue one nobody can manage (E3-4). The projects module
    /// asks through `CheckOrganizationPermission` (D104).
    AdministerProjects,
    /// See and choose the plugins of the organization (E11-4). The plugins
    /// module asks through `CheckOrganizationPermission` (D71).
    ManagePlugins,
    /// Connect the organization with a provider of artificial intelligence,
    /// whose key everyone uses and one pays for (E14-2). The AI plugin asks
    /// through `CheckOrganizationPermission` (D76).
    ConfigureAi,
}

impl OrganizationRole {
    /// The only place that says what each role may do: one row per role.
    /// A new role is a new variant and its row; a new action is denied to
    /// every role but the Owner until its row says otherwise.
    pub fn allows(self, action: OrganizationAction) -> bool {
        use OrganizationAction::{
            AdministerProjects, AnswerOwnershipTransfer, ConfigureAi, CreateProjects, ExpelMembers,
            IssuePasswordReset, Leave, ManageAdmins, ManagePlugins, RegenerateTeamCode, Rename,
            UseProjects, ViewMemberEmails, ViewMembers, ViewTeamCode,
        };
        match self {
            Self::Owner => true,
            Self::Admin => matches!(
                action,
                ViewMembers
                    | ViewMemberEmails
                    | ViewTeamCode
                    | RegenerateTeamCode
                    | Rename
                    | Leave
                    | IssuePasswordReset
                    | ExpelMembers
                    | ManageAdmins
                    | AnswerOwnershipTransfer
                    | CreateProjects
                    | UseProjects
                    | AdministerProjects
                    | ManagePlugins
                    | ConfigureAi
            ),
            Self::Member => matches!(
                action,
                ViewMembers | AnswerOwnershipTransfer | CreateProjects | UseProjects | Leave
            ),
        }
    }

    /// Whether someone else may issue a password reset for a person who
    /// has this role in any organization (D21). An Owner's password is
    /// theirs alone: no admin of any organization may take it from them.
    /// This is about the person receiving the code; whether the actor may
    /// issue it at all is [`Self::allows`].
    pub fn accepts_password_reset_by_others(self) -> bool {
        match self {
            Self::Owner => false,
            Self::Admin | Self::Member => true,
        }
    }

    /// Whether the name this role gives to the organization stays even if
    /// someone else changed it meanwhile (E18-8, D108). The Owner has more
    /// authority than the Admins, who are told and decide again.
    pub fn rename_prevails(self) -> bool {
        match self {
            Self::Owner => true,
            Self::Admin | Self::Member => false,
        }
    }

    /// Whether a member with this role may be expelled (E1-7). The Owner
    /// never is: an organization always keeps its Owner, who only stops
    /// being one by transferring the ownership (E18-5).
    pub fn can_be_expelled(self) -> bool {
        match self {
            Self::Owner => false,
            Self::Admin | Self::Member => true,
        }
    }

    /// Whether someone with this role may leave on their own (E18-9). An
    /// organization always keeps its Owner, who transfers the ownership
    /// first (E18-5).
    pub fn may_leave(self) -> bool {
        match self {
            Self::Owner => false,
            Self::Admin | Self::Member => true,
        }
    }
}

/// Why someone who belonged to an organization is not in it now. Their
/// membership is kept, with its history, but they may do nothing there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Absence {
    /// The Owner or an Admin expelled them (E1-7): they come back only if one
    /// of them readmits them.
    Expelled { since: Timestamp },
    /// They left on their own (E18-9): they come back with the team code
    /// whenever they want.
    Left { since: Timestamp },
}

/// Why a member did not leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaveViolation {
    /// An organization is never without its Owner, who transfers the
    /// ownership first (E18-5).
    IsOwner,
    /// Expelled, or left already.
    NotThere,
}

/// Why someone did not come back with the team code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnViolation {
    WrongTeamCode,
    /// The code does not undo an expulsion (E1-7).
    Expelled,
    AlreadyThere,
}

/// Why a member was not expelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpelViolation {
    /// The Owner is never expelled.
    IsOwner,
    /// Nobody expels themselves.
    OwnAccount,
    AlreadyExpelled,
}

/// Why the role of a member was not changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeRoleViolation {
    /// The Owner's role only changes by transferring the ownership (E18-5).
    IsOwner,
    /// Nobody becomes the Owner by a change of role (E18-5).
    OwnerByTransfer,
    /// An expelled member is readmitted first.
    Expelled,
    /// Who left has no role to change until they come back (E18-9).
    Left,
    SameRole,
}

/// Why a member was not readmitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadmitViolation {
    /// Nobody readmits themselves: an expulsion is undone only by someone
    /// who still holds the authority to do it.
    OwnAccount,
    NotExpelled,
}

/// The organization was not renamed: its name is no longer the one the actor
/// saw (E18-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameChangedMeanwhile;

/// The code given to join is not the team code of the organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrongTeamCode;

/// Where the work lives: a name, its own team code and exactly one Owner.
///
/// The Owner is not a field: it is the member with that role. An
/// organization is only born through [`Self::found`], together with it.
#[derive(Debug, Clone)]
pub struct Organization {
    id: OrganizationId,
    name: OrganizationName,
    team_code: TeamCode,
    revision: u32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl Organization {
    /// The revision of an organization that never changed.
    pub const FIRST_REVISION: u32 = 1;

    /// Founds an organization: the organization, its founder as its Owner
    /// and the event that announces it. There is no other way to create an
    /// organization, so none is ever without an Owner.
    pub fn found(
        id: OrganizationId,
        event_id: Id,
        name: OrganizationName,
        team_code: TeamCode,
        founder: AccountId,
        now: Timestamp,
    ) -> (Self, OrganizationMember, IdentityEvent) {
        let event = IdentityEvent::OrganizationFounded {
            event_id,
            organization_id: id,
            name: name.clone(),
            account_id: founder,
            occurred_at: now,
        };
        let organization = Self {
            id,
            name,
            team_code,
            revision: Self::FIRST_REVISION,
            created_at: now,
            updated_at: now,
        };
        let owner = OrganizationMember::new(id, founder, OrganizationRole::Owner, now);
        (organization, owner, event)
    }

    /// An account joins with the team code it was given, always as a
    /// Member; the event announces it. A code that is not this
    /// organization's admits nobody.
    pub fn admit_with_code(
        &self,
        given: &TeamCode,
        account_id: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> Result<(OrganizationMember, IdentityEvent), WrongTeamCode> {
        if !self.team_code.matches(given) {
            return Err(WrongTeamCode);
        }
        let event = IdentityEvent::MemberJoinedOrganization {
            event_id,
            organization_id: self.id,
            account_id,
            occurred_at: now,
        };
        let member = OrganizationMember::new(self.id, account_id, OrganizationRole::Member, now);
        Ok((member, event))
    }

    /// Someone who left comes back with the team code (E18-9), always as a
    /// Member, whatever they were before; the event is the same as when
    /// joining for the first time. Their membership begins a new period:
    /// nothing granted to them before counts (D25).
    pub fn take_back_with_code(
        &self,
        given: &TeamCode,
        member: &mut OrganizationMember,
        event_id: Id,
        now: Timestamp,
    ) -> Result<IdentityEvent, ReturnViolation> {
        if !self.team_code.matches(given) || member.organization_id != self.id {
            return Err(ReturnViolation::WrongTeamCode);
        }
        match member.absence {
            None => return Err(ReturnViolation::AlreadyThere),
            Some(Absence::Expelled { .. }) => return Err(ReturnViolation::Expelled),
            Some(Absence::Left { .. }) => member.begin_new_period(now),
        }
        Ok(IdentityEvent::MemberJoinedOrganization {
            event_id,
            organization_id: self.id,
            account_id: member.account_id,
            occurred_at: now,
        })
    }

    /// Replaces the team code with a new one (E1-8): from then on only the
    /// new code admits people, and those who already joined stay.
    /// `regenerated_by` is the Owner or the Admin who does it; whether they
    /// may is the use case's to check. The event does not carry the code.
    pub fn regenerate_team_code(
        &mut self,
        team_code: TeamCode,
        event_id: Id,
        regenerated_by: AccountId,
        now: Timestamp,
    ) -> IdentityEvent {
        self.team_code = team_code;
        self.revision = self.revision.saturating_add(1);
        self.updated_at = now;
        IdentityEvent::TeamCodeRegenerated {
            event_id,
            organization_id: self.id,
            account_id: regenerated_by,
            occurred_at: now,
        }
    }

    /// Changes the name (E18-8). `seen` is the name `actor` was looking at:
    /// when it is no longer this one, only the name of a role that prevails
    /// is taken ([`OrganizationRole::rename_prevails`]). The name it already
    /// has changes nothing and announces nothing, whatever was seen, so
    /// repeating a change is safe. Whether `actor` may rename at all is the
    /// use case's to check.
    pub fn rename(
        &mut self,
        name: OrganizationName,
        seen: &str,
        actor: &OrganizationMember,
        event_id: impl FnOnce() -> Id,
        now: Timestamp,
    ) -> Result<Option<IdentityEvent>, NameChangedMeanwhile> {
        if name == self.name {
            return Ok(None);
        }
        if seen != self.name.as_str() && !actor.role().rename_prevails() {
            return Err(NameChangedMeanwhile);
        }
        let previous_name = std::mem::replace(&mut self.name, name);
        self.revision = self.revision.saturating_add(1);
        self.updated_at = now;
        Ok(Some(IdentityEvent::OrganizationRenamed {
            event_id: event_id(),
            organization_id: self.id,
            previous_name,
            name: self.name.clone(),
            account_id: actor.account_id(),
            occurred_at: now,
        }))
    }

    /// Rebuilds an organization from stored data. It emits no event.
    pub fn restore(
        id: OrganizationId,
        name: OrganizationName,
        team_code: TeamCode,
        revision: u32,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            id,
            name,
            team_code,
            revision,
            created_at,
            updated_at,
        }
    }

    pub fn id(&self) -> OrganizationId {
        self.id
    }

    pub fn name(&self) -> &OrganizationName {
        &self.name
    }

    /// Readable on purpose: the Owner and the Admins share it (D19).
    pub fn team_code(&self) -> &TeamCode {
        &self.team_code
    }

    /// Grows by one with every change of the organization. A copy read
    /// before a change cannot be saved over it.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

/// An account in an organization, with its role there. One per account and
/// organization.
///
/// It is only born inside an organization: as its Owner when it is founded,
/// or as a Member when someone joins with the team code. Admin and Owner are
/// reached later, by a change of role or a transfer.
///
/// Who is expelled (E1-7) or leaves (E18-9) is kept, with its history, but
/// may do nothing in the organization until they come back: see [`Absence`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationMember {
    organization_id: OrganizationId,
    account_id: AccountId,
    role: OrganizationRole,
    absence: Option<Absence>,
    revision: u32,
    admission_revision: u32,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl OrganizationMember {
    /// The revision of a member that never changed.
    pub const FIRST_REVISION: u32 = 1;

    /// Only the factory methods of [`Organization`] call it.
    fn new(
        organization_id: OrganizationId,
        account_id: AccountId,
        role: OrganizationRole,
        now: Timestamp,
    ) -> Self {
        Self {
            organization_id,
            account_id,
            role,
            absence: None,
            revision: Self::FIRST_REVISION,
            admission_revision: Self::FIRST_REVISION,
            created_at: now,
            updated_at: now,
        }
    }

    /// Rebuilds a member from stored data. It emits no event.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        organization_id: OrganizationId,
        account_id: AccountId,
        role: OrganizationRole,
        absence: Option<Absence>,
        revision: u32,
        admission_revision: u32,
        created_at: Timestamp,
        updated_at: Timestamp,
    ) -> Self {
        Self {
            organization_id,
            account_id,
            role,
            absence,
            revision,
            admission_revision,
            created_at,
            updated_at,
        }
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    pub fn role(&self) -> OrganizationRole {
        self.role
    }

    /// Why the member is not in the organization now; `None` if it is.
    pub fn absence(&self) -> Option<Absence> {
        self.absence
    }

    /// Whether the member is in the organization now: neither expelled nor
    /// gone. Only then may it do anything there.
    pub fn is_present(&self) -> bool {
        self.absence.is_none()
    }

    pub fn is_expelled(&self) -> bool {
        matches!(self.absence, Some(Absence::Expelled { .. }))
    }

    pub fn has_left(&self) -> bool {
        matches!(self.absence, Some(Absence::Left { .. }))
    }

    /// The member leaves on its own (E18-9): it is kept, with its history,
    /// and may come back with the team code. The Owner transfers the
    /// ownership first (E18-5).
    pub fn leave(&mut self, event_id: Id, now: Timestamp) -> Result<IdentityEvent, LeaveViolation> {
        if !self.is_present() {
            return Err(LeaveViolation::NotThere);
        }
        if !self.role.may_leave() {
            return Err(LeaveViolation::IsOwner);
        }
        self.absence = Some(Absence::Left { since: now });
        self.changed(now);
        Ok(IdentityEvent::MemberLeft {
            event_id,
            organization_id: self.organization_id,
            account_id: self.account_id,
            occurred_at: now,
        })
    }

    /// Expels the member (E1-7): it is kept, with its history, but may do
    /// nothing in the organization until it is readmitted. Who left is
    /// expelled too, so that the team code no longer lets them back (E18-9).
    /// `expelled_by` is the Owner or the Admin who expels; whether they may
    /// is the use case's to check.
    pub fn expel(
        &mut self,
        event_id: Id,
        expelled_by: AccountId,
        now: Timestamp,
    ) -> Result<IdentityEvent, ExpelViolation> {
        if !self.role.can_be_expelled() {
            return Err(ExpelViolation::IsOwner);
        }
        if expelled_by == self.account_id {
            return Err(ExpelViolation::OwnAccount);
        }
        if self.is_expelled() {
            return Err(ExpelViolation::AlreadyExpelled);
        }
        self.absence = Some(Absence::Expelled { since: now });
        self.changed(now);
        Ok(IdentityEvent::MemberExpelled {
            event_id,
            organization_id: self.organization_id,
            account_id: self.account_id,
            expelled_by,
            occurred_at: now,
        })
    }

    /// Readmits an expelled member (E1-7), always as a Member: whoever was
    /// an Admin is named one again only if someone decides so (E18-4).
    ///
    /// Nobody readmits themselves. Authorization is checked before the
    /// member is read, so an Admin expelled in between could otherwise undo
    /// their own expulsion with the authority they had a moment before.
    pub fn readmit(
        &mut self,
        event_id: Id,
        readmitted_by: AccountId,
        now: Timestamp,
    ) -> Result<IdentityEvent, ReadmitViolation> {
        if readmitted_by == self.account_id {
            return Err(ReadmitViolation::OwnAccount);
        }
        if !self.is_expelled() {
            return Err(ReadmitViolation::NotExpelled);
        }
        self.begin_new_period(now);
        Ok(IdentityEvent::MemberReadmitted {
            event_id,
            organization_id: self.organization_id,
            account_id: self.account_id,
            readmitted_by,
            occurred_at: now,
        })
    }

    /// Back in the organization, as a Member. It is a new period: whatever
    /// was granted before it, in this module or another, no longer counts
    /// (D25).
    fn begin_new_period(&mut self, now: Timestamp) {
        self.absence = None;
        self.role = OrganizationRole::Member;
        self.changed(now);
        self.admission_revision = self.revision;
    }

    /// Appoints the member an Admin or removes it as one (E18-4).
    /// `changed_by` is who does it, possibly the member itself; whether
    /// they may is the use case's to check. The admission does not change:
    /// what was granted to the member elsewhere still counts (D25).
    pub fn change_role(
        &mut self,
        event_id: Id,
        role: OrganizationRole,
        changed_by: AccountId,
        now: Timestamp,
    ) -> Result<IdentityEvent, ChangeRoleViolation> {
        if self.role == OrganizationRole::Owner {
            return Err(ChangeRoleViolation::IsOwner);
        }
        if role == OrganizationRole::Owner {
            return Err(ChangeRoleViolation::OwnerByTransfer);
        }
        match self.absence {
            Some(Absence::Expelled { .. }) => return Err(ChangeRoleViolation::Expelled),
            Some(Absence::Left { .. }) => return Err(ChangeRoleViolation::Left),
            None => {}
        }
        if role == self.role {
            return Err(ChangeRoleViolation::SameRole);
        }
        self.role = role;
        self.changed(now);
        Ok(IdentityEvent::OrganizationRoleChanged {
            event_id,
            organization_id: self.organization_id,
            account_id: self.account_id,
            role,
            changed_by,
            occurred_at: now,
        })
    }

    /// The Owner hands the ownership over to another member and becomes an
    /// Admin (E18-5). Both change together or neither does. Only an accepted
    /// [`OwnershipTransfer`](super::OwnershipTransfer) calls it, which has
    /// checked who they are. Their admissions do not change: what was
    /// granted to them elsewhere still counts (D25).
    pub(super) fn hand_over_ownership(owner: &mut Self, recipient: &mut Self, now: Timestamp) {
        owner.role = OrganizationRole::Admin;
        owner.changed(now);
        recipient.role = OrganizationRole::Owner;
        recipient.changed(now);
    }

    /// The account of this member was deactivated or reactivated (E1-10).
    /// Whether it may work in the organization changed, so its membership
    /// takes a new revision: other modules keep copies of that answer
    /// ordered by revision (D25), and without it they would ignore the
    /// change. Deactivating or reactivating an account must call it for
    /// every membership of the account. Its admission does not change.
    pub fn account_activation_changed(&mut self, now: Timestamp) {
        self.changed(now);
    }

    /// Every change moves the revision, so a copy read before it cannot be
    /// saved over it.
    fn changed(&mut self, now: Timestamp) {
        self.revision = self.revision.saturating_add(1);
        self.updated_at = now;
    }

    /// Grows by one with every change of the member. A copy read before a
    /// change cannot be saved over it.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// The revision at which the current period of the member in the
    /// organization began: when it joined, when it was last readmitted or
    /// when it last came back after leaving.
    /// Other modules keep it with what they grant the member (access to a
    /// project, D25), so that anything granted before it came back no
    /// longer counts; changing its role does not change it.
    pub fn admission_revision(&self) -> u32 {
        self.admission_revision
    }

    /// When the account joined the organization.
    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn new_id() -> Id {
        Id::new_v7(at("2026-11-12T10:00:00Z"))
    }

    fn code() -> TeamCode {
        TeamCode::parse("K7QM-2XRD-9TFA").unwrap()
    }

    fn founded() -> (Organization, OrganizationMember, IdentityEvent) {
        Organization::found(
            OrganizationId::new(new_id()),
            new_id(),
            OrganizationName::new("Ceiba").unwrap(),
            code(),
            AccountId::new(new_id()),
            at("2026-11-12T10:00:00Z"),
        )
    }

    #[test]
    fn nobody_else_may_reset_the_password_of_an_owner() {
        assert!(!OrganizationRole::Owner.accepts_password_reset_by_others());
        assert!(OrganizationRole::Admin.accepts_password_reset_by_others());
        assert!(OrganizationRole::Member.accepts_password_reset_by_others());
    }

    #[test]
    fn names_are_trimmed() {
        let name = OrganizationName::new("  Ceiba Work  ").unwrap();
        assert_eq!(name.as_str(), "Ceiba Work");
    }

    #[test]
    fn a_name_needs_something_other_than_spaces() {
        for text in ["", "   ", "\t\n"] {
            assert_eq!(
                OrganizationName::new(text),
                Err(OrganizationNameViolation::Missing),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_name_has_at_most_80_characters_not_bytes() {
        assert!(OrganizationName::new(&"a".repeat(80)).is_ok());
        // 80 accented letters are 160 bytes, still 80 characters.
        assert!(OrganizationName::new(&"ñ".repeat(80)).is_ok());
        assert_eq!(
            OrganizationName::new(&"a".repeat(81)),
            Err(OrganizationNameViolation::TooLong)
        );
        assert_eq!(
            OrganizationName::new("Taller\0Norte"),
            Err(OrganizationNameViolation::InvalidCharacter)
        );
        // The spaces around do not count.
        assert!(OrganizationName::new(&format!("  {}  ", "a".repeat(80))).is_ok());
    }

    #[test]
    fn founding_makes_the_founder_its_owner() {
        let organization_id = OrganizationId::new(new_id());
        let event_id = new_id();
        let founder = AccountId::new(new_id());
        let now = at("2026-11-12T10:00:00Z");

        let (organization, owner, event) = Organization::found(
            organization_id,
            event_id,
            OrganizationName::new("Ceiba").unwrap(),
            code(),
            founder,
            now,
        );

        assert_eq!(organization.id(), organization_id);
        assert_eq!(organization.name().as_str(), "Ceiba");
        assert!(organization.team_code().matches(&code()));
        assert_eq!(organization.revision(), Organization::FIRST_REVISION);
        assert_eq!(organization.created_at(), now);
        assert_eq!(organization.updated_at(), now);

        assert_eq!(owner.organization_id(), organization_id);
        assert_eq!(owner.account_id(), founder);
        assert_eq!(owner.role(), OrganizationRole::Owner);
        assert_eq!(owner.revision(), OrganizationMember::FIRST_REVISION);
        assert_eq!(owner.created_at(), now);
        assert_eq!(owner.updated_at(), now);

        assert_eq!(
            event,
            IdentityEvent::OrganizationFounded {
                event_id,
                organization_id,
                name: OrganizationName::new("Ceiba").unwrap(),
                account_id: founder,
                occurred_at: now,
            }
        );
        assert_eq!(event.name(), "OrganizationFounded");
        assert_eq!(event.account_id(), founder);
        assert_eq!(event.organization_id(), Some(organization_id));
    }

    #[test]
    fn the_team_code_admits_a_member() {
        let (organization, _, _) = founded();
        let account_id = AccountId::new(new_id());
        let event_id = new_id();
        let now = at("2026-11-13T08:00:00Z");
        // Typed as a person would, in lower case.
        let typed = TeamCode::parse("k7qm 2xrd 9tfa").unwrap();

        let (member, event) = organization
            .admit_with_code(&typed, account_id, event_id, now)
            .unwrap();

        assert_eq!(member.organization_id(), organization.id());
        assert_eq!(member.account_id(), account_id);
        assert_eq!(member.role(), OrganizationRole::Member);
        assert_eq!(member.revision(), OrganizationMember::FIRST_REVISION);
        assert_eq!(member.created_at(), now);
        assert_eq!(
            event,
            IdentityEvent::MemberJoinedOrganization {
                event_id,
                organization_id: organization.id(),
                account_id,
                occurred_at: now,
            }
        );
        assert_eq!(event.organization_id(), Some(organization.id()));
    }

    #[test]
    fn another_code_admits_nobody() {
        let (organization, _, _) = founded();
        let other = TeamCode::parse("AAAA-BBBB-CCCC").unwrap();

        let admitted = organization.admit_with_code(
            &other,
            AccountId::new(new_id()),
            new_id(),
            at("2026-11-13T08:00:00Z"),
        );

        assert_eq!(admitted, Err(WrongTeamCode));
    }

    #[test]
    fn each_role_allows_its_row_of_actions() {
        use OrganizationAction::*;
        use OrganizationRole::*;
        let rows = [
            (Owner, [true, true, true, true, true, true, true, true]),
            (Admin, [true, true, true, true, true, true, true, true]),
            (
                Member,
                [true, false, false, false, false, false, true, true],
            ),
        ];
        let actions = [
            ViewMembers,
            ViewMemberEmails,
            ViewTeamCode,
            RegenerateTeamCode,
            IssuePasswordReset,
            ExpelMembers,
            CreateProjects,
            UseProjects,
        ];
        for (role, allowed) in rows {
            for (action, expected) in actions.into_iter().zip(allowed) {
                assert_eq!(role.allows(action), expected, "{role:?} {action:?}");
            }
        }
    }

    #[test]
    fn restoring_keeps_every_field() {
        let organization_id = OrganizationId::new(new_id());
        let account_id = AccountId::new(new_id());
        let joined = at("2026-11-12T10:00:00Z");
        let changed = at("2026-11-14T10:00:00Z");

        let member = OrganizationMember::restore(
            organization_id,
            account_id,
            OrganizationRole::Admin,
            Some(Absence::Expelled { since: changed }),
            3,
            2,
            joined,
            changed,
        );
        assert_eq!(member.organization_id(), organization_id);
        assert_eq!(member.account_id(), account_id);
        assert_eq!(member.role(), OrganizationRole::Admin);
        assert_eq!(member.absence(), Some(Absence::Expelled { since: changed }));
        assert_eq!(member.revision(), 3);
        assert_eq!(member.admission_revision(), 2);
        assert_eq!(member.created_at(), joined);
        assert_eq!(member.updated_at(), changed);

        let organization = Organization::restore(
            organization_id,
            OrganizationName::new("Ceiba").unwrap(),
            code(),
            2,
            joined,
            changed,
        );
        assert_eq!(organization.id(), organization_id);
        assert_eq!(organization.name().as_str(), "Ceiba");
        assert!(organization.team_code().matches(&code()));
        assert_eq!(organization.revision(), 2);
        assert_eq!(organization.created_at(), joined);
        assert_eq!(organization.updated_at(), changed);
    }

    #[test]
    fn regenerating_the_team_code_replaces_it_and_announces_it() {
        let (mut organization, owner, _) = founded();
        let created_at = organization.created_at();
        let new_code = TeamCode::parse("P3HW-8NCE-4JUB").unwrap();
        let event_id = new_id();
        let now = at("2026-11-14T10:00:00Z");

        let event =
            organization.regenerate_team_code(new_code.clone(), event_id, owner.account_id(), now);

        assert!(organization.team_code().matches(&new_code));
        assert!(!organization.team_code().matches(&code()));
        assert_eq!(organization.revision(), Organization::FIRST_REVISION + 1);
        assert_eq!(organization.created_at(), created_at);
        assert_eq!(organization.updated_at(), now);
        assert_eq!(
            event,
            IdentityEvent::TeamCodeRegenerated {
                event_id,
                organization_id: organization.id(),
                account_id: owner.account_id(),
                occurred_at: now,
            }
        );
        assert_eq!(event.name(), "TeamCodeRegenerated");
        assert_eq!(event.account_id(), owner.account_id());
        assert_eq!(event.organization_id(), Some(organization.id()));
    }

    fn name(text: &str) -> OrganizationName {
        OrganizationName::new(text).unwrap()
    }

    #[test]
    fn renaming_replaces_the_name_and_announces_both() {
        let (mut organization, owner, _) = founded();
        let event_id = new_id();
        let now = at("2027-01-02T10:00:00Z");

        let event = organization
            .rename(name("Taller"), "Ceiba", &owner, || event_id, now)
            .unwrap()
            .unwrap();

        assert_eq!(organization.name().as_str(), "Taller");
        assert!(organization.team_code().matches(&code()));
        assert_eq!(organization.revision(), Organization::FIRST_REVISION + 1);
        assert_eq!(organization.updated_at(), now);
        assert_eq!(
            event,
            IdentityEvent::OrganizationRenamed {
                event_id,
                organization_id: organization.id(),
                previous_name: name("Ceiba"),
                name: name("Taller"),
                account_id: owner.account_id(),
                occurred_at: now,
            }
        );
        assert_eq!(event.name(), "OrganizationRenamed");
        assert_eq!(event.id(), event_id);
        assert_eq!(event.account_id(), owner.account_id());
        assert_eq!(event.occurred_at(), now);
        assert_eq!(event.organization_id(), Some(organization.id()));
    }

    #[test]
    fn only_the_name_of_the_owner_stays_over_one_not_seen() {
        let (mut organization, owner, _) = founded();
        let now = at("2027-01-02T10:00:00Z");
        let admin = OrganizationMember::new(
            organization.id(),
            AccountId::new(new_id()),
            OrganizationRole::Admin,
            now,
        );

        let refused = organization.rename(name("Sur"), "Otro", &admin, new_id, now);
        assert_eq!(refused, Err(NameChangedMeanwhile));
        assert_eq!(organization.name().as_str(), "Ceiba");
        assert_eq!(organization.revision(), Organization::FIRST_REVISION);

        let renamed = organization.rename(name("Norte"), "Otro", &owner, new_id, now);
        assert!(matches!(renamed, Ok(Some(_))));
        assert_eq!(organization.name().as_str(), "Norte");

        // The name it has already, whatever was seen.
        let same = organization.rename(name("Norte"), "Otro", &admin, new_id, now);
        assert_eq!(same, Ok(None));
        assert_eq!(organization.revision(), Organization::FIRST_REVISION + 1);
    }

    #[test]
    fn the_previous_team_code_admits_nobody_after_regenerating() {
        let (mut organization, owner, _) = founded();
        let new_code = TeamCode::parse("P3HW-8NCE-4JUB").unwrap();
        organization.regenerate_team_code(
            new_code.clone(),
            new_id(),
            owner.account_id(),
            at("2026-11-14T10:00:00Z"),
        );
        let now = at("2026-11-14T11:00:00Z");

        let with_previous =
            organization.admit_with_code(&code(), AccountId::new(new_id()), new_id(), now);
        let with_new =
            organization.admit_with_code(&new_code, AccountId::new(new_id()), new_id(), now);

        assert_eq!(with_previous, Err(WrongTeamCode));
        assert!(with_new.is_ok());
    }

    fn joined(organization: &Organization, now: Timestamp) -> OrganizationMember {
        let (member, _) = organization
            .admit_with_code(&code(), AccountId::new(new_id()), new_id(), now)
            .unwrap();
        member
    }

    #[test]
    fn expelling_keeps_the_member_and_announces_it() {
        let (organization, owner, _) = founded();
        let now = at("2026-11-13T10:00:00Z");
        let mut member = joined(&organization, at("2026-11-12T10:00:00Z"));
        let event_id = new_id();

        let event = member.expel(event_id, owner.account_id(), now).unwrap();

        assert!(member.is_expelled());
        assert_eq!(member.absence(), Some(Absence::Expelled { since: now }));
        assert_eq!(member.role(), OrganizationRole::Member);
        assert_eq!(member.revision(), OrganizationMember::FIRST_REVISION + 1);
        assert_eq!(member.updated_at(), now);
        assert_eq!(
            event,
            IdentityEvent::MemberExpelled {
                event_id,
                organization_id: organization.id(),
                account_id: member.account_id(),
                expelled_by: owner.account_id(),
                occurred_at: now,
            }
        );
    }

    #[test]
    fn the_owner_is_never_expelled() {
        let (organization, mut owner, _) = founded();
        let admin = joined(&organization, at("2026-11-12T10:00:00Z"));
        let before = owner.clone();
        let refused = owner.expel(new_id(), admin.account_id(), at("2026-11-13T10:00:00Z"));
        assert_eq!(refused, Err(ExpelViolation::IsOwner));
        assert_eq!(owner, before);
        assert!(!OrganizationRole::Owner.can_be_expelled());
        assert!(OrganizationRole::Admin.can_be_expelled());
        assert!(OrganizationRole::Member.can_be_expelled());
    }

    #[test]
    fn nobody_expels_themselves() {
        let (organization, _, _) = founded();
        let mut member = joined(&organization, at("2026-11-12T10:00:00Z"));
        let refused = member.expel(new_id(), member.account_id(), at("2026-11-13T10:00:00Z"));
        assert_eq!(refused, Err(ExpelViolation::OwnAccount));
        assert!(!member.is_expelled());
    }

    #[test]
    fn an_expelled_member_is_not_expelled_again() {
        let (organization, owner, _) = founded();
        let mut member = joined(&organization, at("2026-11-12T10:00:00Z"));
        member
            .expel(new_id(), owner.account_id(), at("2026-11-13T10:00:00Z"))
            .unwrap();
        let before = member.clone();
        let refused = member.expel(new_id(), owner.account_id(), at("2026-11-14T10:00:00Z"));
        assert_eq!(refused, Err(ExpelViolation::AlreadyExpelled));
        assert_eq!(member, before);
    }

    #[test]
    fn readmitting_brings_the_member_back_as_a_member() {
        let (organization, owner, _) = founded();
        let joined_at = at("2026-11-12T10:00:00Z");
        let admin = OrganizationMember::restore(
            organization.id(),
            AccountId::new(new_id()),
            OrganizationRole::Admin,
            Some(Absence::Expelled {
                since: at("2026-11-13T10:00:00Z"),
            }),
            4,
            1,
            joined_at,
            at("2026-11-13T10:00:00Z"),
        );
        let mut member = admin;
        let now = at("2026-11-14T10:00:00Z");
        let event_id = new_id();

        let event = member.readmit(event_id, owner.account_id(), now).unwrap();

        assert!(!member.is_expelled());
        assert_eq!(member.role(), OrganizationRole::Member);
        assert_eq!(member.revision(), 5);
        // A new period in the organization begins with the readmission.
        assert_eq!(member.admission_revision(), 5);
        assert_eq!(member.created_at(), joined_at);
        assert_eq!(member.updated_at(), now);
        assert_eq!(
            event,
            IdentityEvent::MemberReadmitted {
                event_id,
                organization_id: organization.id(),
                account_id: member.account_id(),
                readmitted_by: owner.account_id(),
                occurred_at: now,
            }
        );
    }

    #[test]
    fn a_change_of_the_account_activation_moves_the_revision_on() {
        let (organization, _, _) = founded();
        let mut member = joined(&organization, at("2026-11-12T10:00:00Z"));
        let before = member.clone();
        let now = at("2026-11-14T10:00:00Z");

        member.account_activation_changed(now);

        assert_eq!(member.revision(), before.revision() + 1);
        assert_eq!(member.admission_revision(), before.admission_revision());
        assert_eq!(member.role(), before.role());
        assert_eq!(member.updated_at(), now);
    }

    /// A member of a new organization, and its owner.
    fn member_and_owner() -> (OrganizationMember, AccountId) {
        let (organization, owner, _) = founded();
        let (member, _) = organization
            .admit_with_code(
                organization.team_code(),
                AccountId::new(new_id()),
                new_id(),
                at("2026-11-11T10:00:00Z"),
            )
            .unwrap();
        (member, owner.account_id())
    }

    #[test]
    fn a_member_is_appointed_admin_and_removed_keeping_its_admission() {
        let (mut member, owner) = member_and_owner();
        let now = at("2026-11-12T10:00:00Z");
        let event_id = new_id();

        let event = member
            .change_role(event_id, OrganizationRole::Admin, owner, now)
            .unwrap();

        assert_eq!(member.role(), OrganizationRole::Admin);
        assert_eq!(member.revision(), 2);
        assert_eq!(member.admission_revision(), 1);
        assert_eq!(member.updated_at(), now);
        assert_eq!(
            event,
            IdentityEvent::OrganizationRoleChanged {
                event_id,
                organization_id: member.organization_id(),
                account_id: member.account_id(),
                role: OrganizationRole::Admin,
                changed_by: owner,
                occurred_at: now,
            }
        );
        let own = member.account_id();
        member
            .change_role(new_id(), OrganizationRole::Member, own, now)
            .unwrap();
        assert_eq!(member.role(), OrganizationRole::Member);
        assert_eq!(member.admission_revision(), 1);
    }

    #[test]
    fn a_refused_change_of_role_changes_nothing() {
        let now = at("2026-11-12T10:00:00Z");
        let (_, mut owner, _) = founded();
        let actor = owner.account_id();
        for role in [
            OrganizationRole::Owner,
            OrganizationRole::Admin,
            OrganizationRole::Member,
        ] {
            let before = owner.clone();
            assert_eq!(
                owner.change_role(new_id(), role, actor, now),
                Err(ChangeRoleViolation::IsOwner)
            );
            assert_eq!(owner, before);
        }

        let (mut member, actor) = member_and_owner();
        let before = member.clone();
        assert_eq!(
            member.change_role(new_id(), OrganizationRole::Owner, actor, now),
            Err(ChangeRoleViolation::OwnerByTransfer)
        );
        assert_eq!(
            member.change_role(new_id(), OrganizationRole::Member, actor, now),
            Err(ChangeRoleViolation::SameRole)
        );
        assert_eq!(member, before);

        member.expel(new_id(), actor, now).unwrap();
        let before = member.clone();
        assert_eq!(
            member.change_role(new_id(), OrganizationRole::Owner, actor, now),
            Err(ChangeRoleViolation::OwnerByTransfer)
        );
        // Expelled comes before the role it already has.
        assert_eq!(
            member.change_role(new_id(), OrganizationRole::Member, actor, now),
            Err(ChangeRoleViolation::Expelled)
        );
        assert_eq!(member, before);
    }

    #[test]
    fn nobody_readmits_themselves_even_when_expelled() {
        let (organization, owner, _) = founded();
        let mut member = joined(&organization, at("2026-11-12T10:00:00Z"));
        member
            .expel(new_id(), owner.account_id(), at("2026-11-13T10:00:00Z"))
            .unwrap();
        let before = member.clone();
        let refused = member.readmit(new_id(), member.account_id(), at("2026-11-14T10:00:00Z"));
        assert_eq!(refused, Err(ReadmitViolation::OwnAccount));
        assert_eq!(member, before);
    }

    #[test]
    fn only_an_expelled_member_is_readmitted() {
        let (organization, owner, _) = founded();
        let mut member = joined(&organization, at("2026-11-12T10:00:00Z"));
        let before = member.clone();
        let refused = member.readmit(new_id(), owner.account_id(), at("2026-11-13T10:00:00Z"));
        assert_eq!(refused, Err(ReadmitViolation::NotExpelled));
        assert_eq!(member, before);
    }

    #[test]
    fn leaving_keeps_the_member_and_announces_it() {
        let (organization, _, _) = founded();
        let mut member = joined(&organization, at("2026-11-12T10:00:00Z"));
        let now = at("2026-11-13T10:00:00Z");
        let event_id = new_id();

        let event = member.leave(event_id, now).unwrap();

        assert!(member.has_left() && !member.is_expelled() && !member.is_present());
        assert_eq!(member.absence(), Some(Absence::Left { since: now }));
        assert_eq!(member.revision(), 2);
        assert_eq!(member.admission_revision(), 1);
        assert_eq!(member.updated_at(), now);
        assert_eq!(
            event,
            IdentityEvent::MemberLeft {
                event_id,
                organization_id: organization.id(),
                account_id: member.account_id(),
                occurred_at: now,
            }
        );
    }

    #[test]
    fn neither_the_owner_nor_who_is_not_there_leaves() {
        let (organization, mut owner, _) = founded();
        let now = at("2026-11-13T10:00:00Z");
        let before = owner.clone();
        assert_eq!(owner.leave(new_id(), now), Err(LeaveViolation::IsOwner));
        assert_eq!(owner, before);

        let mut gone = joined(&organization, now);
        let mut expelled = joined(&organization, now);
        gone.leave(new_id(), now).unwrap();
        expelled.expel(new_id(), owner.account_id(), now).unwrap();
        for member in [&mut gone, &mut expelled] {
            let before = member.clone();
            assert_eq!(member.leave(new_id(), now), Err(LeaveViolation::NotThere));
            assert_eq!(*member, before);
        }
    }

    #[test]
    fn who_left_comes_back_with_the_code_as_a_member_in_a_new_period() {
        let (organization, owner, _) = founded();
        let joined_at = at("2026-11-12T10:00:00Z");
        let now = at("2026-11-14T10:00:00Z");
        let mut member = joined(&organization, joined_at);
        member
            .change_role(new_id(), OrganizationRole::Admin, owner.account_id(), now)
            .unwrap();
        member.leave(new_id(), now).unwrap();
        let before = member.clone();

        let wrong = TeamCode::parse("AAAA-BBBB-CCCC").unwrap();
        let refused = organization.take_back_with_code(&wrong, &mut member, new_id(), now);
        assert_eq!(refused, Err(ReturnViolation::WrongTeamCode));
        assert_eq!(member, before);

        let event_id = new_id();
        let event = organization
            .take_back_with_code(&code(), &mut member, event_id, now)
            .unwrap();
        assert!(member.is_present());
        assert_eq!(member.role(), OrganizationRole::Member);
        assert_eq!(member.revision(), 4);
        assert_eq!(member.admission_revision(), 4);
        assert_eq!(member.created_at(), joined_at);
        assert_eq!(event.name(), "MemberJoinedOrganization");
        assert_eq!(event.id(), event_id);

        let refused = organization.take_back_with_code(&code(), &mut member, new_id(), now);
        assert_eq!(refused, Err(ReturnViolation::AlreadyThere));
        member.expel(new_id(), owner.account_id(), now).unwrap();
        let refused = organization.take_back_with_code(&code(), &mut member, new_id(), now);
        assert_eq!(refused, Err(ReturnViolation::Expelled));
    }

    #[test]
    fn who_left_may_be_expelled_so_that_the_code_does_not_let_them_back() {
        let (organization, owner, _) = founded();
        let now = at("2026-11-13T10:00:00Z");
        let mut member = joined(&organization, now);
        member.leave(new_id(), now).unwrap();
        let refused = member.readmit(new_id(), owner.account_id(), now);
        assert_eq!(refused, Err(ReadmitViolation::NotExpelled));
        let role = OrganizationRole::Admin;
        let refused = member.change_role(new_id(), role, owner.account_id(), now);
        assert_eq!(refused, Err(ChangeRoleViolation::Left));

        member.expel(new_id(), owner.account_id(), now).unwrap();

        assert!(member.is_expelled() && !member.has_left());
    }
}
