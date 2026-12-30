//! Changes of the members of a project (E3-1, E3-2, D25). They go through the
//! [`Project`] aggregate, which keeps its invariants: one membership per
//! account and project, always at least one admin, and nobody granted
//! access who may not work in the organization. Each change moves the
//! project's members revision on, which the storage checks when saving.

use ceiba_kernel::{Id, Timestamp};

use super::events::ProjectEvent;
use super::membership::{Membership, Role};
use super::project::Project;
use super::references::AccountId;
use super::standing::OrganizationStanding;

/// Why the members of a project cannot change that way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembersViolation {
    /// The account is already a member of the project, and its membership
    /// still counts.
    AlreadyMember,
    /// The account is not a member of the project.
    NotMember,
    /// It is the only admin of the project, which always keeps one.
    LastAdmin,
    /// The account may not work in the project's organization.
    NotInOrganization,
    /// The membership still counts: its account may work in the
    /// organization within the admission it was granted in.
    StillValid,
    /// The member already has that role: nothing changes.
    SameRole,
    /// An admin of the project removed the account from it (E3-1), so the
    /// code of the project does not let it in again (E3-5, D33).
    RemovedByAdmin,
}

/// One membership to store, change or delete.
///
/// The storage saves some of them only while this module's copy of the
/// organization ([`OrganizationStanding`]) still says what the decision was
/// based on, checked in the same atomic operation (D25): an
/// [`Self::Added`] or [`Self::RoleChanged`] membership must count under it,
/// and a [`Self::Revoked`] one must not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MembershipChange {
    Added(Membership),
    RoleChanged(Membership),
    /// The membership as it was before it was deleted: its own account left,
    /// or it made room for a new one.
    Removed(Membership),
    /// The membership as it was before an admin of the project removed
    /// another account from it (E3-1). Besides deleting it, the storage
    /// remembers it, so the code of the project does not let that account in
    /// again; adding it again ([`Self::Added`]) forgets it (E3-5, D33).
    RemovedByAdmin(Membership),
    /// The membership as it was before it was deleted because it no longer
    /// counts: its account was expelled from the organization, or
    /// readmitted since it was granted.
    Revoked(Membership),
}

impl MembershipChange {
    pub fn membership(&self) -> &Membership {
        match self {
            Self::Added(membership)
            | Self::RoleChanged(membership)
            | Self::Removed(membership)
            | Self::RemovedByAdmin(membership)
            | Self::Revoked(membership) => membership,
        }
    }
}

/// What a change of the members leaves to save, together with the project
/// one members revision later: the memberships and the events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembersUpdate {
    pub changes: Vec<MembershipChange>,
    pub events: Vec<ProjectEvent>,
}

/// The members of a project once `changes` are applied to `current`.
pub fn members_after(current: &[Membership], changes: &[MembershipChange]) -> Vec<Membership> {
    let mut members = current.to_vec();
    for change in changes {
        let changed = change.membership();
        members.retain(|member| {
            member.project_id() != changed.project_id()
                || member.account_id() != changed.account_id()
        });
        if matches!(
            change,
            MembershipChange::Added(_) | MembershipChange::RoleChanged(_)
        ) {
            members.push(changed.clone());
        }
    }
    members
}

/// Whether `changes` take away an admin of the project: one removed or
/// revoked, or given another role.
pub fn removes_an_admin(current: &[Membership], changes: &[MembershipChange]) -> bool {
    changes.iter().any(|change| match change {
        MembershipChange::Removed(membership)
        | MembershipChange::RemovedByAdmin(membership)
        | MembershipChange::Revoked(membership) => membership.role() == Role::Admin,
        MembershipChange::RoleChanged(membership) => {
            membership.role() != Role::Admin
                && current.iter().any(|member| {
                    member.account_id() == membership.account_id() && member.role() == Role::Admin
                })
        }
        MembershipChange::Added(_) => false,
    })
}

/// Whether the project keeps an admin who can act once `changes` are
/// applied to `current` (D25): changes that take away an admin are only
/// saved if some admin left still counts (`counts`, under the stored
/// standing of its account). The storage applies it in the same atomic
/// save, so a decision taken with standings that changed meanwhile cannot
/// leave the project without an admin.
pub fn keeps_an_admin(
    current: &[Membership],
    changes: &[MembershipChange],
    counts: impl Fn(&Membership) -> bool,
) -> bool {
    !removes_an_admin(current, changes)
        || members_after(current, changes)
            .iter()
            .any(|member| member.role() == Role::Admin && counts(member))
}

impl Project {
    /// An admin of the project adds the account of `standing` with `role`
    /// (E3-1), within its current admission in the organization. A
    /// membership of the account that no longer counts (granted before a
    /// readmission) is replaced, with an event for each of the two changes;
    /// `next_event_id` gives the identifier of each. Whether the admin may
    /// is checked by the use case. `members` are the current memberships of
    /// the project.
    #[allow(clippy::too_many_arguments)]
    pub fn add_member(
        &mut self,
        members: &[Membership],
        standing: &OrganizationStanding,
        role: Role,
        added_by: AccountId,
        mut next_event_id: impl FnMut() -> Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        if !standing.may_work() {
            return Err(MembersViolation::NotInOrganization);
        }
        let account = standing.account_id();
        let mut changes = Vec::new();
        let mut events = Vec::new();
        if let Some(current) = self.membership_in(members, account) {
            if current.is_valid_under(standing) {
                return Err(MembersViolation::AlreadyMember);
            }
            // The one that leaves says so too: without its event, the history
            // would show the account added twice.
            changes.push(MembershipChange::Removed(current.clone()));
            events.push(Self::removal_event(current, added_by, next_event_id(), now));
        }
        self.touch_members(now);
        changes.push(MembershipChange::Added(Membership::new(
            self.id(),
            account,
            role,
            standing.admission(),
            now,
        )));
        events.push(ProjectEvent::MemberAdded {
            event_id: next_event_id(),
            project_id: self.id(),
            account_id: account,
            role,
            added_by,
            occurred_at: now,
        });
        Ok(MembersUpdate { changes, events })
    }

    /// The account of `standing` joins the project with its code, as
    /// `Member` (E3-5, D33), within its current admission in the
    /// organization; a membership of it that no longer counts is replaced,
    /// as when an admin adds someone. `removed_by_admin` says whether an
    /// admin of the project removed it ([`MembershipChange::RemovedByAdmin`]):
    /// then only an admin can add it again. The event carries the account
    /// itself as who added it. Whether the code is the project's is checked
    /// by the use case.
    pub fn join_with_code(
        &mut self,
        members: &[Membership],
        standing: &OrganizationStanding,
        removed_by_admin: bool,
        next_event_id: impl FnMut() -> Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        if !standing.may_work() {
            return Err(MembersViolation::NotInOrganization);
        }
        let already = self
            .membership_in(members, standing.account_id())
            .is_some_and(|current| current.is_valid_under(standing));
        if already {
            return Err(MembersViolation::AlreadyMember);
        }
        if removed_by_admin {
            return Err(MembersViolation::RemovedByAdmin);
        }
        self.add_member(
            members,
            standing,
            Role::Member,
            standing.account_id(),
            next_event_id,
            now,
        )
    }

    /// An admin of the project removes `account` from it (E3-1), maybe
    /// themselves; never the last admin that counts. `standings` are the
    /// standings of the admins of the project in its organization: an
    /// admin whose membership does not count under its standing, or that
    /// has none here, is no admin (D25). Whether the actor may is checked by
    /// the use case.
    #[allow(clippy::too_many_arguments)]
    pub fn remove_member(
        &mut self,
        members: &[Membership],
        standings: &[OrganizationStanding],
        account: AccountId,
        removed_by: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        let removed = self
            .membership_in(members, account)
            .ok_or(MembersViolation::NotMember)?
            .clone();
        if self.is_last_admin(members, standings, &removed) {
            return Err(MembersViolation::LastAdmin);
        }
        self.touch_members(now);
        let event = Self::removal_event(&removed, removed_by, event_id, now);
        // Whoever leaves on their own may come back with the code (D33).
        let change = if account == removed_by {
            MembershipChange::Removed(removed)
        } else {
            MembershipChange::RemovedByAdmin(removed)
        };
        Ok(MembersUpdate {
            changes: vec![change],
            events: vec![event],
        })
    }

    /// Removes the membership of the account of `standing` because it no
    /// longer counts under it (D25): the account was expelled from the
    /// organization, or readmitted since the membership was granted. A
    /// membership that still counts is left alone ([`MembersViolation::
    /// StillValid`]). If it was an admin and no other admin counts under
    /// `standings` (those of the admins of the project), the Owner of the
    /// organization (`owner`, its standing) becomes the admin: given the
    /// role if it is already a member whose membership counts under
    /// `owner`; otherwise added within its own admission, replacing the
    /// membership it may have that no longer counts (never given a role:
    /// the storage refuses that, E3-2). The account may be the Owner itself:
    /// expelled, readmitted, and given the ownership before the expulsion
    /// was delivered (E18-5). It then keeps the project with a new
    /// membership, within its own admission. An Owner who may not work in the
    /// organization cannot take over ([`MembersViolation::NotInOrganization`]).
    /// The events carry `revoked_by` as their actor, who expelled or
    /// readmitted; `next_event_id` gives the identifier of each event, one
    /// to three.
    #[allow(clippy::too_many_arguments)]
    pub fn revoke_member(
        &mut self,
        members: &[Membership],
        standings: &[OrganizationStanding],
        standing: &OrganizationStanding,
        owner: &OrganizationStanding,
        revoked_by: AccountId,
        mut next_event_id: impl FnMut() -> Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        let account = standing.account_id();
        let removed = self
            .membership_in(members, account)
            .ok_or(MembersViolation::NotMember)?
            .clone();
        if removed.is_valid_under(standing) {
            return Err(MembersViolation::StillValid);
        }
        let needs_successor = self.is_last_admin(members, standings, &removed);
        if needs_successor && !owner.may_work() {
            return Err(MembersViolation::NotInOrganization);
        }
        self.touch_members(now);
        let mut changes = vec![MembershipChange::Revoked(removed.clone())];
        let mut events = vec![Self::removal_event(
            &removed,
            revoked_by,
            next_event_id(),
            now,
        )];
        if needs_successor {
            // The membership just revoked is not one to replace.
            let current = self
                .membership_in(members, owner.account_id())
                .filter(|_| owner.account_id() != account);
            let succession = self.takes_over(current, owner, revoked_by, next_event_id, now);
            changes.extend(succession.changes);
            events.extend(succession.events);
        }
        Ok(MembersUpdate { changes, events })
    }

    /// The person of `standing` deactivated their account (E1-10): it may
    /// not work anywhere until they come back. Their membership stays as it
    /// is, but if they were the only admin who counts under `standings`
    /// (those of the admins of the project), the Owner of the organization
    /// becomes an admin too, as in [`Self::revoke_member`]. `None` when there
    /// is nothing to do: they may work again, they are not an admin of the
    /// project, or it has another one.
    #[allow(clippy::too_many_arguments)]
    pub fn cover_deactivated_admin(
        &mut self,
        members: &[Membership],
        standings: &[OrganizationStanding],
        standing: &OrganizationStanding,
        owner: &OrganizationStanding,
        next_event_id: impl FnMut() -> Id,
        now: Timestamp,
    ) -> Result<Option<MembersUpdate>, MembersViolation> {
        let account = standing.account_id();
        let left_alone = self
            .membership_in(members, account)
            .is_some_and(|membership| self.is_last_admin(members, standings, membership));
        if standing.may_work() || !left_alone {
            return Ok(None);
        }
        if !owner.may_work() {
            return Err(MembersViolation::NotInOrganization);
        }
        self.touch_members(now);
        let current = self.membership_in(members, owner.account_id());
        Ok(Some(self.takes_over(
            current,
            owner,
            account,
            next_event_id,
            now,
        )))
    }

    /// The account of `standing`, who administers the organization, becomes
    /// an admin of the project (E3-4, D104): given the role if it is already
    /// a member whose membership counts, otherwise added within its current
    /// admission, replacing the one that no longer counts. Everyone else
    /// keeps their role, and it does not matter whether an admin removed the
    /// account before: that only closes the code of the project (D33). The
    /// events carry the account itself as their actor. Whether it
    /// administers the organization is checked by the use case.
    pub fn become_admin(
        &mut self,
        members: &[Membership],
        standing: &OrganizationStanding,
        next_event_id: impl FnMut() -> Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        if !standing.may_work() {
            return Err(MembersViolation::NotInOrganization);
        }
        let account = standing.account_id();
        let current = self.membership_in(members, account);
        if current.is_some_and(|current| {
            current.role() == Role::Admin && current.is_valid_under(standing)
        }) {
            return Err(MembersViolation::SameRole);
        }
        self.touch_members(now);
        Ok(self.takes_over(current, standing, account, next_event_id, now))
    }

    /// The account of `standing` becomes an admin of the project, because of
    /// what `actor` did. `current` is the membership it has, if any.
    fn takes_over(
        &self,
        current: Option<&Membership>,
        standing: &OrganizationStanding,
        actor: AccountId,
        mut next_event_id: impl FnMut() -> Id,
        now: Timestamp,
    ) -> MembersUpdate {
        let account = standing.account_id();
        let mut changes = Vec::new();
        let mut events = Vec::new();
        match current {
            Some(current) if current.is_valid_under(standing) => {
                changes.push(MembershipChange::RoleChanged(
                    current.with_role(Role::Admin, now),
                ));
                events.push(ProjectEvent::MemberRoleChanged {
                    event_id: next_event_id(),
                    project_id: self.id(),
                    account_id: account,
                    role: Role::Admin,
                    changed_by: actor,
                    occurred_at: now,
                });
            }
            stale => {
                // A membership that no longer counts is
                // replaced, as adding someone readmitted does.
                if let Some(stale) = stale {
                    changes.push(MembershipChange::Removed(stale.clone()));
                    events.push(Self::removal_event(stale, actor, next_event_id(), now));
                }
                changes.push(MembershipChange::Added(Membership::new(
                    self.id(),
                    account,
                    Role::Admin,
                    standing.admission(),
                    now,
                )));
                events.push(ProjectEvent::MemberAdded {
                    event_id: next_event_id(),
                    project_id: self.id(),
                    account_id: account,
                    role: Role::Admin,
                    added_by: actor,
                    occurred_at: now,
                });
            }
        }
        MembersUpdate { changes, events }
    }

    /// An admin of the project gives the account of `standing` another
    /// `role` (E3-2), maybe themselves; never takes the admin role from the
    /// last admin that counts. `standings` are those of the admins of the
    /// project, as in [`Self::remove_member`]. Only a membership that
    /// counts under `standing` changes: one that no longer counts (expelled,
    /// or readmitted since it was granted) has to be added again, never
    /// repaired (D25). The membership keeps its admission, so a role change
    /// never makes an old access count again. Whether the actor may is
    /// checked by the use case.
    #[allow(clippy::too_many_arguments)]
    pub fn change_member_role(
        &mut self,
        members: &[Membership],
        standings: &[OrganizationStanding],
        standing: &OrganizationStanding,
        role: Role,
        changed_by: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        let account = standing.account_id();
        let current = self
            .membership_in(members, account)
            .filter(|current| current.is_valid_under(standing))
            .ok_or(MembersViolation::NotMember)?;
        if current.role() == role {
            return Err(MembersViolation::SameRole);
        }
        if role != Role::Admin && self.is_last_admin(members, standings, current) {
            return Err(MembersViolation::LastAdmin);
        }
        self.touch_members(now);
        let event = ProjectEvent::MemberRoleChanged {
            event_id,
            project_id: self.id(),
            account_id: account,
            role,
            changed_by,
            occurred_at: now,
        };
        Ok(MembersUpdate {
            changes: vec![MembershipChange::RoleChanged(current.with_role(role, now))],
            events: vec![event],
        })
    }

    /// The membership of `account` among `members` of this project.
    fn membership_in<'m>(
        &self,
        members: &'m [Membership],
        account: AccountId,
    ) -> Option<&'m Membership> {
        members.iter().find(|membership| {
            membership.project_id() == self.id() && membership.account_id() == account
        })
    }

    /// Whether `membership` is an admin and no other admin among `members`
    /// counts under `standings`: removing it would leave no admin who can
    /// act. An admin whose membership was granted before its current
    /// admission, or that has no standing here, does not count.
    fn is_last_admin(
        &self,
        members: &[Membership],
        standings: &[OrganizationStanding],
        membership: &Membership,
    ) -> bool {
        membership.role() == Role::Admin
            && !members.iter().any(|other| {
                other.project_id() == self.id()
                    && other.account_id() != membership.account_id()
                    && other.role() == Role::Admin
                    && standings
                        .iter()
                        .any(|standing| other.is_valid_under(standing))
            })
    }

    fn removal_event(
        removed: &Membership,
        removed_by: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> ProjectEvent {
        ProjectEvent::MemberRemoved {
            event_id,
            project_id: removed.project_id(),
            account_id: removed.account_id(),
            removed_by,
            occurred_at: now,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::domain::{
        OrganizationId, ProjectAction, ProjectCode, ProjectId, ProjectKey, ProjectName,
        ProjectTemplate,
    };
    use ceiba_kernel::Language;

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-13T10:00:00Z").unwrap()
    }

    fn later() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-14T10:00:00Z").unwrap()
    }

    fn new_id() -> Id {
        Id::new_v7(now())
    }

    /// An organization of the tests and its members' standings.
    struct Organization {
        id: OrganizationId,
    }

    impl Organization {
        fn new() -> Self {
            Self {
                id: OrganizationId::new(new_id()),
            }
        }

        /// A new account that may work in the organization, admitted at 1.
        fn member(&self) -> OrganizationStanding {
            OrganizationStanding::new(self.id, AccountId::new(new_id()), true, 1, 1)
        }
    }

    fn expelled(standing: &OrganizationStanding) -> OrganizationStanding {
        OrganizationStanding::new(
            standing.organization_id(),
            standing.account_id(),
            false,
            standing.version() + 1,
            standing.admission(),
        )
    }

    fn readmitted(standing: &OrganizationStanding) -> OrganizationStanding {
        let version = standing.version() + 2;
        OrganizationStanding::new(
            standing.organization_id(),
            standing.account_id(),
            true,
            version,
            version,
        )
    }

    /// A new project whose creator, its admin, is the first member.
    fn project_of(
        organization: &Organization,
        creator: &OrganizationStanding,
    ) -> (Project, Vec<Membership>) {
        let (project, admin, _) = Project::create(
            ProjectId::new(new_id()),
            new_id(),
            organization.id,
            ProjectKey::new("APP").unwrap(),
            ProjectName::new("Aplicación").unwrap(),
            ProjectTemplate::Scrum,
            Language::Spanish,
            ProjectCode::parse("H4NP-7WQC-3MXE").unwrap(),
            creator.account_id(),
            creator.admission(),
            now(),
        );
        (project, vec![admin])
    }

    fn add(
        project: &mut Project,
        members: &mut Vec<Membership>,
        standing: &OrganizationStanding,
        role: Role,
    ) -> MembersUpdate {
        let admin = members[0].account_id();
        let update = project
            .add_member(members, standing, role, admin, new_id, later())
            .unwrap();
        members.push(update.changes[0].membership().clone());
        update
    }

    #[test]
    fn each_role_allows_its_row_of_actions() {
        use ProjectAction::*;
        let actions = [
            ViewProject,
            WriteIssues,
            DeleteIssues,
            ManagePlanning,
            ExportData,
            ImportData,
            ConfigureProject,
            ManageMembers,
            ManageIntegrations,
            AdministerProject,
        ];
        let rows = [
            (Role::Admin, [true; 10]),
            (
                Role::Member,
                [
                    true, true, true, true, true, true, false, false, false, false,
                ],
            ),
            (
                Role::ReadOnly,
                [
                    true, false, false, false, true, false, false, false, false, false,
                ],
            ),
        ];
        for (role, allowed) in rows {
            for (action, expected) in actions.into_iter().zip(allowed) {
                assert_eq!(role.allows(action), expected, "{role:?} {action:?}");
            }
        }
    }

    #[test]
    fn a_membership_counts_only_within_the_admission_it_was_granted_in() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);
        let granted = &members[1];

        assert!(granted.is_valid_under(&luis));
        assert!(!granted.is_valid_under(&expelled(&luis)));
        // Readmitted: it may work again, but not with what it had before.
        assert!(!granted.is_valid_under(&readmitted(&luis)));
        // Nor under the standing of somebody else.
        assert!(!granted.is_valid_under(&marta));
    }

    #[test]
    fn adding_a_member_moves_the_members_revision_on() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);

        let update = add(&mut project, &mut members, &luis, Role::ReadOnly);

        assert_eq!(project.members_revision(), 2);
        assert_eq!(project.revision(), 1);
        assert_eq!(project.updated_at(), later());
        let [MembershipChange::Added(added)] = &update.changes[..] else {
            panic!("expected an added membership: {update:?}");
        };
        assert_eq!(added.account_id(), luis.account_id());
        assert_eq!(added.role(), Role::ReadOnly);
        assert_eq!(added.admission(), luis.admission());
        assert_eq!(added.revision(), 1);
        assert_eq!(added.created_at(), later());
        assert!(matches!(
            update.events[..],
            [ProjectEvent::MemberAdded { account_id, role: Role::ReadOnly, added_by, .. }]
                if account_id == luis.account_id() && added_by == marta.account_id()
        ));
    }

    #[test]
    fn nobody_is_added_twice() {
        let acme = Organization::new();
        let marta = acme.member();
        let (mut project, members) = project_of(&acme, &marta);

        let result = project.add_member(
            &members,
            &marta,
            Role::Member,
            marta.account_id(),
            new_id,
            later(),
        );

        assert_eq!(result, Err(MembersViolation::AlreadyMember));
        assert_eq!(project.members_revision(), 1);
    }

    #[test]
    fn nobody_who_may_not_work_in_the_organization_is_added() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = expelled(&acme.member());
        let (mut project, members) = project_of(&acme, &marta);

        let result = project.add_member(
            &members,
            &luis,
            Role::Member,
            marta.account_id(),
            new_id,
            later(),
        );

        assert_eq!(result, Err(MembersViolation::NotInOrganization));
        assert_eq!(project.members_revision(), 1);
    }

    #[test]
    fn adding_again_someone_readmitted_replaces_what_it_had_before() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);
        let before = members[1].clone();

        let again = readmitted(&luis);
        let update = project
            .add_member(
                &members,
                &again,
                Role::Member,
                marta.account_id(),
                new_id,
                later(),
            )
            .unwrap();

        let [
            MembershipChange::Removed(removed),
            MembershipChange::Added(added),
        ] = &update.changes[..]
        else {
            panic!("expected a removal and an addition: {update:?}");
        };
        assert!(matches!(
            update.events[..],
            [
                ProjectEvent::MemberRemoved { account_id: left, removed_by, .. },
                ProjectEvent::MemberAdded { account_id: joined, added_by, .. },
            ] if left == luis.account_id()
                && joined == luis.account_id()
                && removed_by == marta.account_id()
                && added_by == marta.account_id()
        ));
        assert_eq!(removed, &before);
        assert_eq!(added.role(), Role::Member);
        assert_eq!(added.admission(), again.admission());
        assert_eq!(update.events.len(), 2);
    }

    #[test]
    fn removing_a_member_keeps_the_last_admin() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);

        let standings = [marta, luis];
        let removal = project.remove_member(
            &members,
            &standings,
            marta.account_id(),
            marta.account_id(),
            new_id(),
            later(),
        );
        assert_eq!(removal, Err(MembersViolation::LastAdmin));
        assert_eq!(project.members_revision(), 2);

        let update = project
            .remove_member(
                &members,
                &standings,
                luis.account_id(),
                marta.account_id(),
                new_id(),
                later(),
            )
            .unwrap();
        assert_eq!(project.members_revision(), 3);
        assert_eq!(
            update.changes,
            vec![MembershipChange::RemovedByAdmin(members[1].clone())]
        );
        assert!(matches!(
            update.events[..],
            [ProjectEvent::MemberRemoved { account_id, removed_by, .. }]
                if account_id == luis.account_id() && removed_by == marta.account_id()
        ));
    }

    #[test]
    fn whoever_leaves_on_their_own_is_not_removed_by_an_admin() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);

        let update = project
            .remove_member(
                &members,
                &[marta, luis],
                marta.account_id(),
                marta.account_id(),
                new_id(),
                later(),
            )
            .unwrap();

        assert_eq!(
            update.changes,
            vec![MembershipChange::Removed(members[0].clone())]
        );
    }

    #[test]
    fn joining_with_the_code_makes_a_member_added_by_itself() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, members) = project_of(&acme, &marta);

        let update = project
            .join_with_code(&members, &luis, false, new_id, later())
            .unwrap();

        assert_eq!(project.members_revision(), 2);
        let [MembershipChange::Added(added)] = &update.changes[..] else {
            panic!("expected an addition: {update:?}");
        };
        assert_eq!(added.account_id(), luis.account_id());
        assert_eq!(added.role(), Role::Member);
        assert!(matches!(
            update.events[..],
            [ProjectEvent::MemberAdded { account_id, added_by, role: Role::Member, .. }]
                if account_id == luis.account_id() && added_by == luis.account_id()
        ));
    }

    #[test]
    fn the_code_does_not_let_in_who_cannot_work_is_a_member_or_was_removed_by_an_admin() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);

        assert_eq!(
            project.join_with_code(&members, &expelled(&luis), false, new_id, later()),
            Err(MembersViolation::NotInOrganization)
        );
        assert_eq!(
            project.join_with_code(&members, &luis, true, new_id, later()),
            Err(MembersViolation::RemovedByAdmin)
        );
        add(&mut project, &mut members, &luis, Role::ReadOnly);
        // Already a member: that answer first, whatever happened before.
        assert_eq!(
            project.join_with_code(&members, &luis, true, new_id, later()),
            Err(MembersViolation::AlreadyMember)
        );
        assert_eq!(project.members_revision(), 2);
    }

    #[test]
    fn joining_with_the_code_replaces_a_membership_of_before_a_readmission() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);
        let before = members[1].clone();

        let again = readmitted(&luis);
        let update = project
            .join_with_code(&members, &again, false, new_id, later())
            .unwrap();

        let [
            MembershipChange::Removed(removed),
            MembershipChange::Added(added),
        ] = &update.changes[..]
        else {
            panic!("expected a removal and an addition: {update:?}");
        };
        assert!(matches!(
            update.events[..],
            [
                ProjectEvent::MemberRemoved { account_id: left, removed_by, .. },
                ProjectEvent::MemberAdded { account_id: joined, added_by, .. },
            ] if left == luis.account_id()
                && joined == luis.account_id()
                && removed_by == luis.account_id()
                && added_by == luis.account_id()
        ));
        assert_eq!(removed, &before);
        assert_eq!(added.role(), Role::Member);
        assert_eq!(added.admission(), again.admission());
    }

    #[test]
    fn an_admin_leaves_when_another_admin_stays() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);

        let standings = [marta, luis];
        let update = project
            .remove_member(
                &members,
                &standings,
                marta.account_id(),
                marta.account_id(),
                new_id(),
                later(),
            )
            .unwrap();

        assert_eq!(update.changes.len(), 1);
    }

    #[test]
    fn only_members_are_removed() {
        let acme = Organization::new();
        let marta = acme.member();
        let (mut project, members) = project_of(&acme, &marta);

        let standings = [marta];
        let removal = project.remove_member(
            &members,
            &standings,
            AccountId::new(new_id()),
            marta.account_id(),
            new_id(),
            later(),
        );

        assert_eq!(removal, Err(MembersViolation::NotMember));
    }

    #[test]
    fn the_owner_is_added_as_admin_when_the_only_admin_is_revoked() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let owner = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);

        let standings = [expelled(&marta), luis, owner];
        let update = project
            .revoke_member(
                &members,
                &standings,
                &expelled(&marta),
                &owner,
                owner.account_id(),
                new_id,
                later(),
            )
            .unwrap();

        assert_eq!(project.members_revision(), 3);
        let [
            MembershipChange::Revoked(removed),
            MembershipChange::Added(added),
        ] = &update.changes[..]
        else {
            panic!("expected a revocation and an addition: {update:?}");
        };
        assert_eq!(removed.account_id(), marta.account_id());
        assert_eq!(added.account_id(), owner.account_id());
        assert_eq!(added.role(), Role::Admin);
        assert_eq!(added.admission(), owner.admission());
        assert!(matches!(
            update.events[..],
            [
                ProjectEvent::MemberRemoved { account_id: removed, removed_by, .. },
                ProjectEvent::MemberAdded { account_id: added, role: Role::Admin, added_by, .. },
            ] if removed == marta.account_id()
                && added == owner.account_id()
                && removed_by == owner.account_id()
                && added_by == owner.account_id()
        ));
    }

    #[test]
    fn the_owner_already_in_the_project_becomes_its_admin() {
        let acme = Organization::new();
        let marta = acme.member();
        let owner = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &owner, Role::ReadOnly);

        let standings = [expelled(&marta), owner];
        let update = project
            .revoke_member(
                &members,
                &standings,
                &expelled(&marta),
                &owner,
                owner.account_id(),
                new_id,
                later(),
            )
            .unwrap();

        let [
            MembershipChange::Revoked(_),
            MembershipChange::RoleChanged(promoted),
        ] = &update.changes[..]
        else {
            panic!("expected a revocation and a role change: {update:?}");
        };
        assert_eq!(promoted.account_id(), owner.account_id());
        assert_eq!(promoted.role(), Role::Admin);
        assert_eq!(promoted.revision(), 2);
        assert_eq!(update.events[1].name(), "MemberRoleChanged");
    }

    #[test]
    fn the_owner_whose_membership_no_longer_counts_gets_a_new_one_as_admin() {
        let acme = Organization::new();
        let marta = acme.member();
        let owner = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &owner, Role::ReadOnly);
        let before = members[1].clone();
        // The Owner's membership was granted within an admission that is
        // over (after a transfer of ownership, E18-5, it could be).
        let owner_now = readmitted(&owner);

        let standings = [expelled(&marta), owner_now];
        let update = project
            .revoke_member(
                &members,
                &standings,
                &expelled(&marta),
                &owner_now,
                owner.account_id(),
                new_id,
                later(),
            )
            .unwrap();

        // Never a role change of a membership that does not count: the
        // storage would refuse it (E3-2).
        let [
            MembershipChange::Revoked(revoked),
            MembershipChange::Removed(replaced),
            MembershipChange::Added(added),
        ] = &update.changes[..]
        else {
            panic!("expected a revocation, a removal and an addition: {update:?}");
        };
        assert_eq!(revoked.account_id(), marta.account_id());
        assert_eq!(replaced, &before);
        assert_eq!(added.account_id(), owner.account_id());
        assert_eq!(added.role(), Role::Admin);
        assert_eq!(added.admission(), owner_now.admission());
        assert!(added.is_valid_under(&owner_now));
        let revoked_by = owner.account_id();
        assert!(matches!(
            update.events[..],
            [
                ProjectEvent::MemberRemoved { account_id: first, removed_by: by_first, .. },
                ProjectEvent::MemberRemoved { account_id: second, removed_by: by_second, .. },
                ProjectEvent::MemberAdded { account_id: third, role: Role::Admin, added_by, .. },
            ] if first == marta.account_id()
                && second == owner.account_id()
                && third == owner.account_id()
                && [by_first, by_second, added_by] == [revoked_by; 3]
        ));
        let ids: Vec<Id> = update.events.iter().map(ProjectEvent::id).collect();
        assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2]);
        assert!(keeps_an_admin(&members, &update.changes, |member| {
            standings.iter().any(|s| member.is_valid_under(s))
        }));
    }

    #[test]
    fn the_only_admin_who_came_back_as_the_owner_keeps_the_project() {
        // Expelled, readmitted and given the ownership (E18-5) before the
        // expulsion was delivered: the account revoked is the Owner.
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);
        let marta_now = readmitted(&marta);

        let standings = [marta_now, luis];
        let update = project
            .revoke_member(
                &members,
                &standings,
                &marta_now,
                &marta_now,
                luis.account_id(),
                new_id,
                later(),
            )
            .unwrap();

        let [
            MembershipChange::Revoked(removed),
            MembershipChange::Added(added),
        ] = &update.changes[..]
        else {
            panic!("expected a revocation and an addition: {update:?}");
        };
        assert_eq!(removed, &members[0]);
        assert_eq!(added.account_id(), marta.account_id());
        assert_eq!(added.role(), Role::Admin);
        assert!(added.is_valid_under(&marta_now));
        let names: Vec<_> = update.events.iter().map(ProjectEvent::name).collect();
        assert_eq!(names, ["MemberRemoved", "MemberAdded"]);
        assert!(keeps_an_admin(&members, &update.changes, |member| {
            standings.iter().any(|s| member.is_valid_under(s))
        }));
    }

    #[test]
    fn an_owner_who_may_not_work_does_not_take_over() {
        let acme = Organization::new();
        let marta = acme.member();
        let owner = expelled(&acme.member());
        let (mut project, members) = project_of(&acme, &marta);

        let result = project.revoke_member(
            &members,
            &[expelled(&marta)],
            &expelled(&marta),
            &owner,
            owner.account_id(),
            new_id,
            later(),
        );

        assert_eq!(result, Err(MembersViolation::NotInOrganization));
        assert_eq!(project.members_revision(), 1);
    }

    #[test]
    fn the_owner_does_not_join_when_another_admin_stays() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let owner = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);

        let standings = [expelled(&marta), luis, owner];
        let update = project
            .revoke_member(
                &members,
                &standings,
                &expelled(&marta),
                &owner,
                owner.account_id(),
                new_id,
                later(),
            )
            .unwrap();

        assert_eq!(update.changes.len(), 1);
        assert_eq!(update.events.len(), 1);
    }

    #[test]
    fn what_was_granted_before_a_readmission_is_revoked_and_what_came_after_is_not() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);
        let again = readmitted(&luis);

        // Granted before: revoked, even though it may work again.
        let mut revoked = project.clone();
        let standings = [marta, again];
        let update = revoked
            .revoke_member(
                &members,
                &standings,
                &again,
                &marta,
                marta.account_id(),
                new_id,
                later(),
            )
            .unwrap();
        assert_eq!(
            update.changes,
            vec![MembershipChange::Revoked(members[1].clone())]
        );

        // Granted after: left alone.
        let regranted = vec![
            members[0].clone(),
            Membership::new(
                project.id(),
                luis.account_id(),
                Role::Member,
                again.admission(),
                later(),
            ),
        ];
        let kept = project.revoke_member(
            &regranted,
            &standings,
            &again,
            &marta,
            marta.account_id(),
            new_id,
            later(),
        );
        assert_eq!(kept, Err(MembersViolation::StillValid));
    }

    #[test]
    fn a_member_of_no_project_is_not_revoked_from_it() {
        let acme = Organization::new();
        let marta = acme.member();
        let (mut project, members) = project_of(&acme, &marta);

        let standings = [marta];
        let removal = project.revoke_member(
            &members,
            &standings,
            &expelled(&acme.member()),
            &marta,
            marta.account_id(),
            new_id,
            later(),
        );

        assert_eq!(removal, Err(MembersViolation::NotMember));
        assert_eq!(project.members_revision(), 1);
    }

    #[test]
    fn an_admin_whose_membership_no_longer_counts_is_no_admin() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let owner = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);
        // Readmitted: its admin membership, granted before, no longer counts.
        let standings = [marta, readmitted(&luis), owner];

        let removal = project.remove_member(
            &members,
            &standings,
            marta.account_id(),
            marta.account_id(),
            new_id(),
            later(),
        );
        assert_eq!(removal, Err(MembersViolation::LastAdmin));

        // Nor does it stop the Owner from taking over the only admin's place.
        let standings = [expelled(&marta), readmitted(&luis), owner];
        let update = project
            .revoke_member(
                &members,
                &standings,
                &expelled(&marta),
                &owner,
                owner.account_id(),
                new_id,
                later(),
            )
            .unwrap();
        assert!(matches!(
            &update.changes[..],
            [MembershipChange::Revoked(_), MembershipChange::Added(added)]
                if added.account_id() == owner.account_id() && added.role() == Role::Admin
        ));
    }

    #[test]
    fn taking_away_an_admin_needs_another_admin_who_counts() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);
        // Decided while luis counted; since then, luis was expelled.
        let update = project
            .remove_member(
                &members,
                &[marta, luis],
                marta.account_id(),
                marta.account_id(),
                new_id(),
                later(),
            )
            .unwrap();
        let expelled_luis = expelled(&luis);
        let counts_now = |member: &Membership| {
            [marta, expelled_luis]
                .iter()
                .any(|standing| member.is_valid_under(standing))
        };

        assert!(removes_an_admin(&members, &update.changes));
        assert!(!keeps_an_admin(&members, &update.changes, counts_now));
        // With luis still counting, it is kept.
        let counts_before =
            |member: &Membership| [marta, luis].iter().any(|s| member.is_valid_under(s));
        assert!(keeps_an_admin(&members, &update.changes, counts_before));
        // Adding someone takes no admin away.
        let sara = acme.member();
        let mut other = project.clone();
        let addition = other
            .add_member(
                &members,
                &sara,
                Role::Member,
                marta.account_id(),
                new_id,
                later(),
            )
            .unwrap();
        assert!(keeps_an_admin(&members, &addition.changes, |_| false));
    }

    /// The admin (the first member) gives the account of `standing` `role`.
    fn change_role(
        project: &mut Project,
        members: &[Membership],
        standings: &[OrganizationStanding],
        standing: &OrganizationStanding,
        role: Role,
    ) -> Result<MembersUpdate, MembersViolation> {
        let admin = members[0].account_id();
        project.change_member_role(members, standings, standing, role, admin, new_id(), later())
    }

    #[test]
    fn changing_a_role_keeps_the_admission_and_moves_the_revisions_on() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);
        let before = members[1].clone();

        let update = change_role(&mut project, &members, &[marta], &luis, Role::ReadOnly).unwrap();

        assert_eq!(project.members_revision(), 3);
        assert_eq!(project.updated_at(), later());
        let [MembershipChange::RoleChanged(changed)] = &update.changes[..] else {
            panic!("expected a role change: {update:?}");
        };
        assert_eq!(changed.account_id(), luis.account_id());
        assert_eq!(changed.role(), Role::ReadOnly);
        assert_eq!(changed.revision(), before.revision() + 1);
        assert_eq!(changed.admission(), before.admission());
        assert_eq!(changed.created_at(), before.created_at());
        assert_eq!(changed.updated_at(), later());
        assert!(matches!(
            update.events[..],
            [ProjectEvent::MemberRoleChanged { account_id, role: Role::ReadOnly, changed_by, occurred_at, .. }]
                if account_id == luis.account_id()
                    && changed_by == marta.account_id()
                    && occurred_at == later()
        ));
    }

    #[test]
    fn promoting_someone_never_changes_their_admission() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::ReadOnly);

        let update = change_role(&mut project, &members, &[marta], &luis, Role::Admin).unwrap();

        let promoted = update.changes[0].membership();
        assert_eq!(promoted.role(), Role::Admin);
        assert_eq!(promoted.admission(), members[1].admission());
        assert!(promoted.is_valid_under(&luis));
        // Promoting takes no admin away.
        assert!(!removes_an_admin(&members, &update.changes));
        assert!(keeps_an_admin(&members, &update.changes, |_| false));
    }

    #[test]
    fn only_the_role_of_a_member_changes() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, members) = project_of(&acme, &marta);

        let result = change_role(&mut project, &members, &[marta], &luis, Role::Admin);

        assert_eq!(result, Err(MembersViolation::NotMember));
        assert_eq!(project.members_revision(), 1);
    }

    #[test]
    fn the_role_of_a_membership_that_no_longer_counts_does_not_change() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);

        // Expelled, or readmitted since it was granted: it has to be added
        // again, never repaired by a role change.
        for standing in [expelled(&luis), readmitted(&luis)] {
            let result = change_role(&mut project, &members, &[marta], &standing, Role::Admin);
            assert_eq!(result, Err(MembersViolation::NotMember));
            assert_eq!(project.members_revision(), 2);
        }
    }

    #[test]
    fn giving_the_role_it_already_has_changes_nothing() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);

        let result = change_role(&mut project, &members, &[marta], &luis, Role::Member);
        assert_eq!(result, Err(MembersViolation::SameRole));
        // Also for the last admin: it is not being demoted.
        let result = change_role(&mut project, &members, &[marta], &marta, Role::Admin);
        assert_eq!(result, Err(MembersViolation::SameRole));
        assert_eq!(project.members_revision(), 2);
    }

    #[test]
    fn the_last_admin_is_not_demoted_not_even_by_itself() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Member);

        for role in [Role::Member, Role::ReadOnly] {
            let result = change_role(&mut project, &members, &[marta], &marta, role);
            assert_eq!(result, Err(MembersViolation::LastAdmin));
            assert_eq!(project.members_revision(), 2);
        }
    }

    #[test]
    fn an_admin_is_demoted_while_another_admin_counts() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);

        // Marta demotes herself: luis is still an admin who counts.
        let update =
            change_role(&mut project, &members, &[marta, luis], &marta, Role::Member).unwrap();

        assert_eq!(update.changes[0].membership().role(), Role::Member);
        assert!(removes_an_admin(&members, &update.changes));
        let counts = |member: &Membership| [marta, luis].iter().any(|s| member.is_valid_under(s));
        assert!(keeps_an_admin(&members, &update.changes, counts));
        // Had luis stopped counting before the save, it would not be kept.
        let expelled_luis = expelled(&luis);
        let counts_now = |member: &Membership| {
            [marta, expelled_luis]
                .iter()
                .any(|standing| member.is_valid_under(standing))
        };
        assert!(!keeps_an_admin(&members, &update.changes, counts_now));
    }

    #[test]
    fn an_admin_is_not_demoted_when_the_other_admin_no_longer_counts() {
        let acme = Organization::new();
        let marta = acme.member();
        let luis = acme.member();
        let (mut project, mut members) = project_of(&acme, &marta);
        add(&mut project, &mut members, &luis, Role::Admin);

        for other in [expelled(&luis), readmitted(&luis)] {
            let result = change_role(
                &mut project,
                &members,
                &[marta, other],
                &marta,
                Role::ReadOnly,
            );
            assert_eq!(result, Err(MembersViolation::LastAdmin));
            assert_eq!(project.members_revision(), 2);
        }
        // Nor without its standing.
        let result = change_role(&mut project, &members, &[marta], &marta, Role::Member);
        assert_eq!(result, Err(MembersViolation::LastAdmin));
    }
}
