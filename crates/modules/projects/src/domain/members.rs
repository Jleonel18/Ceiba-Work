//! Changes of the members of a project (E3-1, D25). They go through the
//! [`Project`] aggregate, which keeps its invariants: one membership per
//! account and project, and always at least one admin. Each change moves
//! the project's members revision on, which the storage checks when saving.

use ceiba_kernel::{Id, Timestamp};

use super::events::ProjectEvent;
use super::membership::{Membership, Role};
use super::project::Project;
use super::references::AccountId;

/// Why the members of a project cannot change that way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembersViolation {
    /// The account is already a member of the project.
    AlreadyMember,
    /// The account is not a member of the project.
    NotMember,
    /// It is the only admin of the project, which always keeps one.
    LastAdmin,
}

/// One membership to store, change or delete.
///
/// The storage saves some of them only while the organization still says
/// what the decision was based on (D25), checked in the same transaction:
/// someone [`Self::Added`] must still be able to work in the organization,
/// and someone [`Self::Expelled`] must still be unable to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MembershipChange {
    Added(Membership),
    RoleChanged(Membership),
    /// The membership as it was before an admin removed it.
    Removed(Membership),
    /// The membership as it was before its account, expelled from the
    /// organization, left the project.
    Expelled(Membership),
}

impl MembershipChange {
    pub fn membership(&self) -> &Membership {
        match self {
            Self::Added(membership)
            | Self::RoleChanged(membership)
            | Self::Removed(membership)
            | Self::Expelled(membership) => membership,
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

impl Project {
    /// An admin of the project adds `account` with `role` (E3-1). Whether
    /// the admin may, and whether the account may work in the
    /// organization, is checked by the use case. `members` are the current
    /// memberships of the project.
    #[allow(clippy::too_many_arguments)]
    pub fn add_member(
        &mut self,
        members: &[Membership],
        account: AccountId,
        role: Role,
        added_by: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        if self.membership_in(members, account).is_some() {
            return Err(MembersViolation::AlreadyMember);
        }
        self.touch_members(now);
        let added = Membership::new(self.id(), account, role, now);
        let event = ProjectEvent::MemberAdded {
            event_id,
            project_id: self.id(),
            account_id: account,
            role,
            added_by,
            occurred_at: now,
        };
        Ok(MembersUpdate {
            changes: vec![MembershipChange::Added(added)],
            events: vec![event],
        })
    }

    /// An admin of the project removes `account` from it (E3-1), maybe
    /// themselves; never the last admin. Whether the admin may is checked
    /// by the use case.
    pub fn remove_member(
        &mut self,
        members: &[Membership],
        account: AccountId,
        removed_by: AccountId,
        event_id: Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        let removed = self
            .membership_in(members, account)
            .ok_or(MembersViolation::NotMember)?
            .clone();
        if self.is_last_admin(members, &removed) {
            return Err(MembersViolation::LastAdmin);
        }
        self.touch_members(now);
        let event = Self::removal_event(&removed, removed_by, event_id, now);
        Ok(MembersUpdate {
            changes: vec![MembershipChange::Removed(removed)],
            events: vec![event],
        })
    }

    /// `account` was expelled from the organization by `expelled_by`, so it
    /// leaves the project (D25). If it was the only admin, `owner`, the
    /// Owner of the organization, becomes the admin: added, or given the
    /// role if already a member. The events carry `expelled_by` as their
    /// actor; `succession_event_id` is only used when the Owner takes over.
    #[allow(clippy::too_many_arguments)]
    pub fn remove_expelled_member(
        &mut self,
        members: &[Membership],
        account: AccountId,
        owner: AccountId,
        expelled_by: AccountId,
        removal_event_id: Id,
        succession_event_id: Id,
        now: Timestamp,
    ) -> Result<MembersUpdate, MembersViolation> {
        let removed = self
            .membership_in(members, account)
            .ok_or(MembersViolation::NotMember)?
            .clone();
        let needs_successor = self.is_last_admin(members, &removed);
        // The Owner cannot be expelled, so it never succeeds itself.
        if needs_successor && owner == account {
            return Err(MembersViolation::LastAdmin);
        }
        self.touch_members(now);
        let mut changes = vec![MembershipChange::Expelled(removed.clone())];
        let mut events = vec![Self::removal_event(
            &removed,
            expelled_by,
            removal_event_id,
            now,
        )];
        if needs_successor {
            match self.membership_in(members, owner) {
                Some(current) => {
                    changes.push(MembershipChange::RoleChanged(
                        current.with_role(Role::Admin, now),
                    ));
                    events.push(ProjectEvent::MemberRoleChanged {
                        event_id: succession_event_id,
                        project_id: self.id(),
                        account_id: owner,
                        role: Role::Admin,
                        changed_by: expelled_by,
                        occurred_at: now,
                    });
                }
                None => {
                    changes.push(MembershipChange::Added(Membership::new(
                        self.id(),
                        owner,
                        Role::Admin,
                        now,
                    )));
                    events.push(ProjectEvent::MemberAdded {
                        event_id: succession_event_id,
                        project_id: self.id(),
                        account_id: owner,
                        role: Role::Admin,
                        added_by: expelled_by,
                        occurred_at: now,
                    });
                }
            }
        }
        Ok(MembersUpdate { changes, events })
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

    /// Whether `membership` is the only admin among `members`.
    fn is_last_admin(&self, members: &[Membership], membership: &Membership) -> bool {
        membership.role() == Role::Admin
            && !members.iter().any(|other| {
                other.project_id() == self.id()
                    && other.account_id() != membership.account_id()
                    && other.role() == Role::Admin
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
        OrganizationId, ProjectAction, ProjectId, ProjectKey, ProjectName, ProjectTemplate,
    };

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-13T10:00:00Z").unwrap()
    }

    fn later() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-14T10:00:00Z").unwrap()
    }

    fn new_account() -> AccountId {
        AccountId::new(Id::new_v7(now()))
    }

    /// A new project whose creator, its admin, is the first member.
    fn project_of(creator: AccountId) -> (Project, Vec<Membership>) {
        let (project, admin, _) = Project::create(
            ProjectId::new(Id::new_v7(now())),
            Id::new_v7(now()),
            OrganizationId::new(Id::new_v7(now())),
            ProjectKey::new("APP").unwrap(),
            ProjectName::new("Aplicación").unwrap(),
            ProjectTemplate::Scrum,
            creator,
            now(),
        );
        (project, vec![admin])
    }

    fn add(
        project: &mut Project,
        members: &mut Vec<Membership>,
        account: AccountId,
        role: Role,
    ) -> MembersUpdate {
        let admin = members[0].account_id();
        let update = project
            .add_member(members, account, role, admin, Id::new_v7(now()), later())
            .unwrap();
        members.push(update.changes[0].membership().clone());
        update
    }

    #[test]
    fn only_an_admin_may_manage_members() {
        assert!(Role::Admin.allows(ProjectAction::ManageMembers));
        assert!(!Role::Member.allows(ProjectAction::ManageMembers));
        assert!(!Role::ReadOnly.allows(ProjectAction::ManageMembers));
    }

    #[test]
    fn adding_a_member_moves_the_members_revision_on() {
        let marta = new_account();
        let luis = new_account();
        let (mut project, mut members) = project_of(marta);

        let update = add(&mut project, &mut members, luis, Role::ReadOnly);

        assert_eq!(project.members_revision(), 2);
        assert_eq!(project.revision(), 1);
        assert_eq!(project.updated_at(), later());
        let MembershipChange::Added(added) = &update.changes[0] else {
            panic!("expected an added membership: {update:?}");
        };
        assert_eq!(added.account_id(), luis);
        assert_eq!(added.role(), Role::ReadOnly);
        assert_eq!(added.revision(), 1);
        assert_eq!(added.created_at(), later());
        assert!(matches!(
            update.events[..],
            [ProjectEvent::MemberAdded { account_id, role: Role::ReadOnly, added_by, .. }]
                if account_id == luis && added_by == marta
        ));
    }

    #[test]
    fn nobody_is_added_twice() {
        let marta = new_account();
        let (mut project, members) = project_of(marta);

        let result = project.add_member(
            &members,
            marta,
            Role::Member,
            marta,
            Id::new_v7(now()),
            later(),
        );

        assert_eq!(result, Err(MembersViolation::AlreadyMember));
        assert_eq!(project.members_revision(), 1);
    }

    #[test]
    fn removing_a_member_keeps_the_last_admin() {
        let marta = new_account();
        let luis = new_account();
        let (mut project, mut members) = project_of(marta);
        add(&mut project, &mut members, luis, Role::Member);

        let removal = project.remove_member(&members, marta, marta, Id::new_v7(now()), later());
        assert_eq!(removal, Err(MembersViolation::LastAdmin));
        assert_eq!(project.members_revision(), 2);

        let update = project
            .remove_member(&members, luis, marta, Id::new_v7(now()), later())
            .unwrap();
        assert_eq!(project.members_revision(), 3);
        assert_eq!(
            update.changes,
            vec![MembershipChange::Removed(members[1].clone())]
        );
        assert!(matches!(
            update.events[..],
            [ProjectEvent::MemberRemoved { account_id, removed_by, .. }]
                if account_id == luis && removed_by == marta
        ));
    }

    #[test]
    fn an_admin_leaves_when_another_admin_stays() {
        let marta = new_account();
        let luis = new_account();
        let (mut project, mut members) = project_of(marta);
        add(&mut project, &mut members, luis, Role::Admin);

        let update = project
            .remove_member(&members, marta, marta, Id::new_v7(now()), later())
            .unwrap();

        assert_eq!(update.changes.len(), 1);
    }

    #[test]
    fn only_members_are_removed() {
        let marta = new_account();
        let (mut project, members) = project_of(marta);

        let removal =
            project.remove_member(&members, new_account(), marta, Id::new_v7(now()), later());

        assert_eq!(removal, Err(MembersViolation::NotMember));
    }

    #[test]
    fn the_owner_is_added_as_admin_when_the_only_admin_is_expelled() {
        let marta = new_account();
        let luis = new_account();
        let owner = new_account();
        let (mut project, mut members) = project_of(marta);
        add(&mut project, &mut members, luis, Role::Member);

        let update = project
            .remove_expelled_member(
                &members,
                marta,
                owner,
                owner,
                Id::new_v7(now()),
                Id::new_v7(now()),
                later(),
            )
            .unwrap();

        assert_eq!(project.members_revision(), 3);
        let [
            MembershipChange::Expelled(removed),
            MembershipChange::Added(added),
        ] = &update.changes[..]
        else {
            panic!("expected a removal and an addition: {update:?}");
        };
        assert_eq!(removed.account_id(), marta);
        assert_eq!(added.account_id(), owner);
        assert_eq!(added.role(), Role::Admin);
        assert!(matches!(
            update.events[..],
            [
                ProjectEvent::MemberRemoved { account_id: removed, removed_by, .. },
                ProjectEvent::MemberAdded { account_id: added, role: Role::Admin, added_by, .. },
            ] if removed == marta && added == owner && removed_by == owner && added_by == owner
        ));
    }

    #[test]
    fn the_owner_already_in_the_project_becomes_its_admin() {
        let marta = new_account();
        let owner = new_account();
        let (mut project, mut members) = project_of(marta);
        add(&mut project, &mut members, owner, Role::ReadOnly);

        let update = project
            .remove_expelled_member(
                &members,
                marta,
                owner,
                owner,
                Id::new_v7(now()),
                Id::new_v7(now()),
                later(),
            )
            .unwrap();

        let [
            MembershipChange::Expelled(_),
            MembershipChange::RoleChanged(promoted),
        ] = &update.changes[..]
        else {
            panic!("expected a removal and a role change: {update:?}");
        };
        assert_eq!(promoted.account_id(), owner);
        assert_eq!(promoted.role(), Role::Admin);
        assert_eq!(promoted.revision(), 2);
        assert_eq!(update.events[1].name(), "MemberRoleChanged");
    }

    #[test]
    fn the_owner_does_not_join_when_another_admin_stays() {
        let marta = new_account();
        let luis = new_account();
        let owner = new_account();
        let (mut project, mut members) = project_of(marta);
        add(&mut project, &mut members, luis, Role::Admin);

        let update = project
            .remove_expelled_member(
                &members,
                marta,
                owner,
                owner,
                Id::new_v7(now()),
                Id::new_v7(now()),
                later(),
            )
            .unwrap();

        assert_eq!(update.changes.len(), 1);
        assert_eq!(update.events.len(), 1);
    }

    #[test]
    fn a_member_of_no_project_is_not_expelled_from_it() {
        let marta = new_account();
        let (mut project, members) = project_of(marta);

        let removal = project.remove_expelled_member(
            &members,
            new_account(),
            marta,
            marta,
            Id::new_v7(now()),
            Id::new_v7(now()),
            later(),
        );

        assert_eq!(removal, Err(MembersViolation::NotMember));
        assert_eq!(project.members_revision(), 1);
    }
}
