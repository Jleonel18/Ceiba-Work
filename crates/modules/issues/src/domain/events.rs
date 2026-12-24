use ceiba_kernel::{Id, Timestamp};

use super::attachment::AttachmentId;
use super::comment::CommentId;
use super::fields::IssueField;
use super::issue::{IssueId, IssueKey, IssueNumber, IssueType};
use super::rank::Rank;
use super::references::{AccountId, OrganizationId, ProjectId, StatusId};
use super::title::IssueTitle;

/// Event kinds that describe changes to an issue and belong to its history.
pub const HISTORY_KINDS: [&str; 6] = [
    "IssueCreated",
    "IssueFieldChanged",
    "IssueTransitioned",
    "CommentAdded",
    "AttachmentAdded",
    "AttachmentRemoved",
];

/// Domain events of the issues module. Every state change emits one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueEvent {
    /// An issue was created (E4-1). It carries what other modules need to
    /// know of the issue without reading it (D40); not its description,
    /// which whoever needs it reads through a use case.
    IssueCreated {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        number: IssueNumber,
        /// The key when it was created; the project may change its key
        /// later.
        key: IssueKey,
        issue_type: IssueType,
        title: IssueTitle,
        /// The status it starts in, with the name it had then.
        status_id: StatusId,
        status_name: String,
        parent_id: Option<IssueId>,
        /// Who created it: its reporter.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// One field of an issue changed (E4-2), with its value before and
    /// after as one text: the title, the description, the assignee, the
    /// priority, the points, the epic, the labels or a date. An edit that
    /// changes several fields emits one of these per field. A change of
    /// the description carries no values, only that it changed (D45).
    IssueFieldChanged {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        /// The revision of the issue after the change.
        revision: u64,
        field: IssueField,
        old_value: Option<String>,
        new_value: Option<String>,
        /// Who edited it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An issue moved from one status of the workflow to another (E4-3,
    /// D47), with both statuses and the names they had then.
    IssueTransitioned {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        /// The revision of the issue after the move.
        revision: u64,
        from_status_id: StatusId,
        from_status_name: String,
        to_status_id: StatusId,
        to_status_name: String,
        /// Who moved it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An issue changed its position in the project (E5-4, D54). This is a
    /// board update, not part of the issue's history.
    IssueRanked {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        rank: Rank,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// A comment was written on an issue (E4-4, D49), with its identifier.
    /// It does not carry the body: the history is append-only, and whoever
    /// wants it reads the comments.
    CommentAdded {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        comment_id: CommentId,
        /// Who wrote it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// A file was attached to an issue (E4-6, D82), with the name it has.
    AttachmentAdded {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        attachment_id: AttachmentId,
        file_name: String,
        /// Who attached it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// A file was removed from an issue, and its content is gone (E4-6,
    /// D82). The name stays, so that the history can tell which one it was.
    AttachmentRemoved {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        attachment_id: AttachmentId,
        file_name: String,
        /// Who removed it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An account started watching an issue (E4-7, D50). This changes the
    /// account's preference, not the issue.
    IssueWatched {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An account stopped watching an issue (E4-7, D50). This changes the
    /// account's preference, not the issue.
    IssueUnwatched {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An issue was deleted (E4-8, D48): it is no longer seen, and its
    /// number is never given again. It carries the number and the title the
    /// issue had, so the history can name it.
    IssueDeleted {
        event_id: Id,
        organization_id: OrganizationId,
        project_id: ProjectId,
        issue_id: IssueId,
        number: IssueNumber,
        title: IssueTitle,
        /// Who deleted it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl IssueEvent {
    pub fn id(&self) -> Id {
        match self {
            Self::IssueCreated { event_id, .. }
            | Self::IssueFieldChanged { event_id, .. }
            | Self::IssueTransitioned { event_id, .. }
            | Self::IssueRanked { event_id, .. }
            | Self::CommentAdded { event_id, .. }
            | Self::AttachmentAdded { event_id, .. }
            | Self::AttachmentRemoved { event_id, .. }
            | Self::IssueWatched { event_id, .. }
            | Self::IssueUnwatched { event_id, .. }
            | Self::IssueDeleted { event_id, .. } => *event_id,
        }
    }

    /// The name of the event, as it is stored and shown.
    pub fn name(&self) -> &'static str {
        match self {
            Self::IssueCreated { .. } => "IssueCreated",
            Self::IssueFieldChanged { .. } => "IssueFieldChanged",
            Self::IssueTransitioned { .. } => "IssueTransitioned",
            Self::IssueRanked { .. } => "IssueRanked",
            Self::CommentAdded { .. } => "CommentAdded",
            Self::AttachmentAdded { .. } => "AttachmentAdded",
            Self::AttachmentRemoved { .. } => "AttachmentRemoved",
            Self::IssueWatched { .. } => "IssueWatched",
            Self::IssueUnwatched { .. } => "IssueUnwatched",
            Self::IssueDeleted { .. } => "IssueDeleted",
        }
    }

    pub fn organization_id(&self) -> OrganizationId {
        match self {
            Self::IssueCreated {
                organization_id, ..
            }
            | Self::IssueFieldChanged {
                organization_id, ..
            }
            | Self::IssueTransitioned {
                organization_id, ..
            }
            | Self::IssueRanked {
                organization_id, ..
            }
            | Self::CommentAdded {
                organization_id, ..
            }
            | Self::AttachmentAdded {
                organization_id, ..
            }
            | Self::AttachmentRemoved {
                organization_id, ..
            }
            | Self::IssueWatched {
                organization_id, ..
            }
            | Self::IssueUnwatched {
                organization_id, ..
            }
            | Self::IssueDeleted {
                organization_id, ..
            } => *organization_id,
        }
    }

    pub fn project_id(&self) -> ProjectId {
        match self {
            Self::IssueCreated { project_id, .. }
            | Self::IssueFieldChanged { project_id, .. }
            | Self::IssueTransitioned { project_id, .. }
            | Self::IssueRanked { project_id, .. }
            | Self::CommentAdded { project_id, .. }
            | Self::AttachmentAdded { project_id, .. }
            | Self::AttachmentRemoved { project_id, .. }
            | Self::IssueWatched { project_id, .. }
            | Self::IssueUnwatched { project_id, .. }
            | Self::IssueDeleted { project_id, .. } => *project_id,
        }
    }

    pub fn issue_id(&self) -> IssueId {
        match self {
            Self::IssueCreated { issue_id, .. }
            | Self::IssueFieldChanged { issue_id, .. }
            | Self::IssueTransitioned { issue_id, .. }
            | Self::IssueRanked { issue_id, .. }
            | Self::CommentAdded { issue_id, .. }
            | Self::AttachmentAdded { issue_id, .. }
            | Self::AttachmentRemoved { issue_id, .. }
            | Self::IssueWatched { issue_id, .. }
            | Self::IssueUnwatched { issue_id, .. }
            | Self::IssueDeleted { issue_id, .. } => *issue_id,
        }
    }

    /// Who did it.
    pub fn actor(&self) -> AccountId {
        match self {
            Self::IssueCreated { account_id, .. }
            | Self::IssueFieldChanged { account_id, .. }
            | Self::IssueTransitioned { account_id, .. }
            | Self::IssueRanked { account_id, .. }
            | Self::CommentAdded { account_id, .. }
            | Self::AttachmentAdded { account_id, .. }
            | Self::AttachmentRemoved { account_id, .. }
            | Self::IssueWatched { account_id, .. }
            | Self::IssueUnwatched { account_id, .. }
            | Self::IssueDeleted { account_id, .. } => *account_id,
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::IssueCreated { occurred_at, .. }
            | Self::IssueFieldChanged { occurred_at, .. }
            | Self::IssueTransitioned { occurred_at, .. }
            | Self::IssueRanked { occurred_at, .. }
            | Self::CommentAdded { occurred_at, .. }
            | Self::AttachmentAdded { occurred_at, .. }
            | Self::AttachmentRemoved { occurred_at, .. }
            | Self::IssueWatched { occurred_at, .. }
            | Self::IssueUnwatched { occurred_at, .. }
            | Self::IssueDeleted { occurred_at, .. } => *occurred_at,
        }
    }

    /// This event, moved to the millisecond after `previous` unless it
    /// already falls in a later millisecond (D50): two watch preference
    /// changes of the same issue and account never share an instant, so the
    /// last one by time is the last one made. Milliseconds, because that is
    /// what SQLite keeps.
    pub fn occurring_after(mut self, previous: Option<Timestamp>) -> Self {
        let Some(previous) = previous else {
            return self;
        };
        let previous_millis = previous.as_unix_millis();
        if self.occurred_at().as_unix_millis() > previous_millis {
            return self;
        }
        // Past the last representable instant nothing is later: kept as is.
        let Ok(next) = Timestamp::from_unix_millis(previous_millis.saturating_add(1)) else {
            return self;
        };
        match &mut self {
            Self::IssueCreated { occurred_at, .. }
            | Self::IssueFieldChanged { occurred_at, .. }
            | Self::IssueTransitioned { occurred_at, .. }
            | Self::IssueRanked { occurred_at, .. }
            | Self::CommentAdded { occurred_at, .. }
            | Self::AttachmentAdded { occurred_at, .. }
            | Self::AttachmentRemoved { occurred_at, .. }
            | Self::IssueWatched { occurred_at, .. }
            | Self::IssueUnwatched { occurred_at, .. }
            | Self::IssueDeleted { occurred_at, .. } => *occurred_at = next,
        }
        self
    }

    /// Whether this event describes a change to the issue, rather than a
    /// personal preference or its deletion (D50).
    pub fn belongs_to_history(&self) -> bool {
        matches!(
            self,
            Self::IssueCreated { .. }
                | Self::IssueFieldChanged { .. }
                | Self::IssueTransitioned { .. }
                | Self::CommentAdded { .. }
                | Self::AttachmentAdded { .. }
                | Self::AttachmentRemoved { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ceiba_kernel::{Id, Timestamp};

    use super::super::references::ProjectKey;
    use super::*;

    fn id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }

    fn watched_at(millis: i64) -> IssueEvent {
        IssueEvent::IssueWatched {
            event_id: id(),
            organization_id: OrganizationId::new(id()),
            project_id: ProjectId::new(id()),
            issue_id: IssueId::new(id()),
            account_id: AccountId::new(id()),
            occurred_at: Timestamp::from_unix_millis(millis).unwrap(),
        }
    }

    #[test]
    fn a_preference_change_never_shares_the_millisecond_of_the_last() {
        let at = |millis| Timestamp::from_unix_millis(millis).unwrap();
        // Nothing before, or already later: unchanged.
        assert_eq!(watched_at(10).occurring_after(None).occurred_at(), at(10));
        assert_eq!(
            watched_at(11).occurring_after(Some(at(10))).occurred_at(),
            at(11)
        );
        // The same millisecond, or earlier: the one after the last.
        assert_eq!(
            watched_at(10).occurring_after(Some(at(10))).occurred_at(),
            at(11)
        );
        assert_eq!(
            watched_at(7).occurring_after(Some(at(10))).occurred_at(),
            at(11)
        );
    }

    #[test]
    fn the_history_rule_and_kinds_match_every_event_variant() {
        let organization_id = OrganizationId::new(id());
        let project_id = ProjectId::new(id());
        let issue_id = IssueId::new(id());
        let account_id = AccountId::new(id());
        let status_id = StatusId::new(id());
        let events = [
            IssueEvent::IssueCreated {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                number: IssueNumber::FIRST,
                key: IssueKey::new(ProjectKey::new("PC"), IssueNumber::FIRST),
                issue_type: IssueType::Task,
                title: IssueTitle::new("Task").unwrap(),
                status_id,
                status_name: "To do".to_owned(),
                parent_id: None,
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::IssueFieldChanged {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                revision: 2,
                field: IssueField::Title,
                old_value: Some("Old".to_owned()),
                new_value: Some("New".to_owned()),
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::IssueTransitioned {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                revision: 2,
                from_status_id: status_id,
                from_status_name: "To do".to_owned(),
                to_status_id: status_id,
                to_status_name: "Done".to_owned(),
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::IssueRanked {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                rank: Rank::parse("i").unwrap(),
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::CommentAdded {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                comment_id: CommentId::new(id()),
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::AttachmentAdded {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                attachment_id: AttachmentId::new(id()),
                file_name: "notes.txt".to_owned(),
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::AttachmentRemoved {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                attachment_id: AttachmentId::new(id()),
                file_name: "notes.txt".to_owned(),
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::IssueWatched {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::IssueUnwatched {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
            IssueEvent::IssueDeleted {
                event_id: id(),
                organization_id,
                project_id,
                issue_id,
                number: IssueNumber::FIRST,
                title: IssueTitle::new("Task").unwrap(),
                account_id,
                occurred_at: Timestamp::UNIX_EPOCH,
            },
        ];
        assert_eq!(
            HISTORY_KINDS,
            [
                "IssueCreated",
                "IssueFieldChanged",
                "IssueTransitioned",
                "CommentAdded",
                "AttachmentAdded",
                "AttachmentRemoved"
            ]
        );
        for event in events {
            assert_eq!(
                event.belongs_to_history(),
                HISTORY_KINDS.contains(&event.name()),
                "{}",
                event.name()
            );
        }
    }
}
