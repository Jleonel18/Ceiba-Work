use std::fmt;

use ceiba_kernel::{Id, Timestamp, is_storable};

use super::dependency::Blockers;
use super::events::IssueEvent;
use super::fields::{
    DateViolation, FieldChange, IssueDate, IssueField, IssuePoints, LabelViolation, Labels,
    Priority,
};
use super::rank::Rank;
use super::references::{
    AccountId, OrganizationId, ProjectId, ProjectKey, SprintId, Status, StatusId, VersionId,
};
use super::title::{IssueTitle, TitleViolation};

/// Identifier of an [`Issue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IssueId(Id);

impl IssueId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// The type of an issue (E4-1). The hierarchy is epic → story, task or bug
/// → subtask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssueType {
    Epic,
    Story,
    Task,
    Bug,
    Subtask,
}

impl IssueType {
    pub const ALL: [Self; 5] = [
        Self::Epic,
        Self::Story,
        Self::Task,
        Self::Bug,
        Self::Subtask,
    ];

    /// Whether issues of this type are planned in a sprint or the backlog
    /// and ordered in the backlog view (D55, D57): stories, tasks and bugs.
    /// An epic has no sprint, and a subtask is where its parent is.
    pub fn is_planned(self) -> bool {
        matches!(self, Self::Story | Self::Task | Self::Bug)
    }

    /// How high the type is in the hierarchy: an issue only has as children
    /// issues of a lower level.
    pub fn level(self) -> u8 {
        match self {
            Self::Subtask => 0,
            Self::Story | Self::Task | Self::Bug => 1,
            Self::Epic => 2,
        }
    }
}

/// The number of an issue within its project: it starts at 1 in every
/// project, grows by one and is never reused (D40). The issues module keeps
/// the counter, and the repository takes the next number in the same
/// transaction that stores the issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IssueNumber(u32);

impl IssueNumber {
    pub const FIRST: Self = Self(1);

    pub fn new(number: u32) -> Option<Self> {
        (number >= 1).then_some(Self(number))
    }

    pub fn get(&self) -> u32 {
        self.0
    }

    /// The number after this one, if it still fits.
    pub fn next(&self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

impl fmt::Display for IssueNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// The key of an issue, `PC-1`: the key of its project and its number. It
/// is composed when the issue is read, with the current key of the project,
/// so changing the key of the project does not touch its issues (D40).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IssueKey {
    project: ProjectKey,
    number: IssueNumber,
}

impl IssueKey {
    pub fn new(project: ProjectKey, number: IssueNumber) -> Self {
        Self { project, number }
    }

    pub fn project(&self) -> &ProjectKey {
        &self.project
    }

    pub fn number(&self) -> IssueNumber {
        self.number
    }
}

impl fmt::Display for IssueKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}-{}", self.project, self.number)
    }
}

/// Why an issue cannot be created or edited as asked (E4-1, E4-2, D40).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueViolation {
    Title(TitleViolation),
    /// The description has the NUL character, which not every storage
    /// engine can keep.
    DescriptionInvalidCharacter,
    /// A subtask always hangs from a parent issue.
    SubtaskWithoutParent,
    /// The parent of a subtask can be neither an epic nor another subtask.
    SubtaskParentNotAllowed,
    /// An epic has no parent.
    EpicWithParent,
    /// The parent of a story, a task or a bug must be an epic.
    ParentNotEpic,
    /// No issue of the project has that identifier. One of another project
    /// is not found either.
    ParentNotFound,
    /// An epic has no points (E4-2).
    EpicWithPoints,
    /// The start date is after the due date (E4-2).
    StartAfterDue,
    /// An epic is not planned in a sprint (E6-2, D55).
    EpicWithSprint,
    /// A subtask has no sprint of its own: it is where its parent is (E6-2,
    /// D55).
    SubtaskWithSprint,
    /// No sprint of the project has that identifier (E6-2, D55). One of
    /// another project is not found either.
    SprintNotFound,
    /// A subtask has no version of its own: it goes in that of its parent
    /// (E7-1, D84).
    SubtaskWithVersion,
    /// No version of the project has that identifier (E7-1, D84). One of
    /// another project is not found either.
    VersionNotFound,
    /// An issue does not block itself (E4-9, D78).
    BlockedByItself,
    /// No issue of the project has the identifier of one that blocks it
    /// (E4-9, D78). One of another project is not found either.
    BlockerNotFound,
    /// More than [`super::MAX_BLOCKERS`] issues block it (E4-9, D78).
    TooManyBlockers,
    /// Its blockers wait for it, directly or through others (E4-9, D78).
    BlockedInCircle,
    Label(LabelViolation),
    Date(DateViolation),
}

impl From<LabelViolation> for IssueViolation {
    fn from(violation: LabelViolation) -> Self {
        Self::Label(violation)
    }
}

impl From<DateViolation> for IssueViolation {
    fn from(violation: DateViolation) -> Self {
        Self::Date(violation)
    }
}

impl From<TitleViolation> for IssueViolation {
    fn from(violation: TitleViolation) -> Self {
        Self::Title(violation)
    }
}

/// Who creates an issue, when, and the identifier of the event it emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Creation {
    pub event_id: Id,
    pub actor: AccountId,
    pub now: Timestamp,
}

/// What a new issue is asked to be. [`Issue::create`] checks it.
#[derive(Debug, Clone, Copy)]
pub struct NewIssue<'a> {
    pub id: IssueId,
    pub project_id: ProjectId,
    pub organization_id: OrganizationId,
    /// The current key of the project, for the key the event carries.
    pub project_key: &'a ProjectKey,
    pub issue_type: IssueType,
    pub title: &'a str,
    /// Markdown, kept as it was written.
    pub description: Option<&'a str>,
    /// The parent issue, already read; `None` when there is none.
    pub parent: Option<&'a Issue>,
    /// The first status of the to-do group of the workflow (D37, D40).
    pub status: &'a Status,
}

/// What an edit of an issue is asked to be (E4-2). The use case resolves
/// the parent and checks who may be the assignee; [`Issue::edit`] checks
/// the rest of the rules.
#[derive(Debug, Clone, Copy)]
pub struct IssueEdit<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub assignee: Option<AccountId>,
    pub priority: Option<Priority>,
    pub points: Option<u32>,
    /// The parent issue, already read; `None` when there is none.
    pub parent: Option<&'a Issue>,
    pub labels: &'a [String],
    pub start_date: Option<&'a str>,
    pub due_date: Option<&'a str>,
    /// The sprint of a story, a task or a bug (E6-2, D55). The use case
    /// checks first that it is a sprint of the project that is not closed.
    pub sprint: Option<SprintId>,
    /// The version it is delivered in (E7-1, D84). The use case checks first
    /// that it is an unreleased version of the project.
    pub version: Option<VersionId>,
    /// The issues that must be done before it, already read (E4-9, D78);
    /// `None` keeps the ones it has. That they do not wait for it is
    /// checked where they are stored ([`super::waits_in_circle`]).
    pub blockers: Option<&'a [Issue]>,
}

/// An issue after an edit, with the fields that changed (E4-2). An edit
/// that changes nothing keeps the revision and has no changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditOutcome {
    pub issue: Issue,
    pub changes: Vec<FieldChange>,
}

/// An issue that passed every rule but has no number yet: the repository
/// gives it the next number of its project in the same transaction that
/// stores it (D40), with [`IssueDraft::numbered`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueDraft {
    id: IssueId,
    project_id: ProjectId,
    organization_id: OrganizationId,
    project_key: ProjectKey,
    issue_type: IssueType,
    title: IssueTitle,
    description: Option<String>,
    status: Status,
    parent_id: Option<IssueId>,
    creation: Creation,
}

impl IssueDraft {
    pub fn id(&self) -> IssueId {
        self.id
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    /// The parent of the issue, which the repository checks is still seen
    /// when it stores it (D48).
    pub fn parent_id(&self) -> Option<IssueId> {
        self.parent_id
    }

    /// The status the issue starts in, whose retirement decision the
    /// repository looks at when it stores it (D42).
    pub fn status_id(&self) -> StatusId {
        self.status.id
    }

    /// The issue with its number, and the `IssueCreated` event to store
    /// with it.
    pub fn numbered(self, number: IssueNumber, rank: Rank) -> (Issue, IssueEvent) {
        let event = IssueEvent::IssueCreated {
            event_id: self.creation.event_id,
            organization_id: self.organization_id,
            project_id: self.project_id,
            issue_id: self.id,
            number,
            key: IssueKey::new(self.project_key, number),
            issue_type: self.issue_type,
            title: self.title.clone(),
            status_id: self.status.id,
            status_name: self.status.name,
            parent_id: self.parent_id,
            account_id: self.creation.actor,
            occurred_at: self.creation.now,
        };
        let issue = Issue {
            id: self.id,
            project_id: self.project_id,
            organization_id: self.organization_id,
            number,
            issue_type: self.issue_type,
            title: self.title,
            description: self.description,
            status_id: self.status.id,
            parent_id: self.parent_id,
            assignee_id: None,
            priority: None,
            points: None,
            labels: Labels::default(),
            start_date: None,
            due_date: None,
            sprint_id: None,
            version_id: None,
            reporter_id: self.creation.actor,
            created_at: self.creation.now,
            updated_at: self.creation.now,
            revision: 1,
            rank,
            blockers: Blockers::default(),
        };
        (issue, event)
    }
}

/// An issue of a project (E4-1): an epic, a story, a task, a bug or a
/// subtask.
///
/// Invariants: its title has 1 to 255 characters without spaces at the
/// sides; a subtask always has a parent, which is neither an epic nor
/// another subtask; an epic has no parent; the parent of a story, a task or
/// a bug is an epic; the parent belongs to the same project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    id: IssueId,
    project_id: ProjectId,
    organization_id: OrganizationId,
    number: IssueNumber,
    issue_type: IssueType,
    title: IssueTitle,
    description: Option<String>,
    status_id: StatusId,
    parent_id: Option<IssueId>,
    assignee_id: Option<AccountId>,
    priority: Option<Priority>,
    points: Option<IssuePoints>,
    labels: Labels,
    start_date: Option<IssueDate>,
    due_date: Option<IssueDate>,
    /// Only a story, a task or a bug has one; a subtask is where its parent
    /// is (E6-2, D55).
    sprint_id: Option<SprintId>,
    /// Any issue but a subtask, which goes in that of its parent (E7-1, D84).
    version_id: Option<VersionId>,
    reporter_id: AccountId,
    created_at: Timestamp,
    updated_at: Timestamp,
    /// Starts at 1 and grows with every edit (E4-2).
    revision: u64,
    rank: Rank,
    /// The issues of its project that must be done before it (E4-9, D78).
    blockers: Blockers,
}

impl Issue {
    /// Checks a new issue against the rules of the domain (D40). The issue
    /// starts in the status given, with its creator as reporter, created
    /// and updated now, at revision 1; the repository numbers it when it
    /// stores it.
    pub fn create(new: NewIssue<'_>, creation: Creation) -> Result<IssueDraft, IssueViolation> {
        let title = IssueTitle::new(new.title)?;
        Self::check_description(new.description)?;
        let parent_id = Self::check_parent(new.issue_type, new.parent, new.project_id)?;
        Ok(IssueDraft {
            id: new.id,
            project_id: new.project_id,
            organization_id: new.organization_id,
            project_key: new.project_key.clone(),
            issue_type: new.issue_type,
            title,
            description: new.description.map(str::to_owned),
            status: new.status.clone(),
            parent_id,
            creation,
        })
    }

    /// Applies an edit (E4-2): checks every field and every rule again, and
    /// answers the issue at its next revision with the fields that changed.
    /// An edit that changes nothing keeps the revision and has no changes,
    /// so it emits no event.
    pub fn edit(&self, edit: IssueEdit<'_>, now: Timestamp) -> Result<EditOutcome, IssueViolation> {
        let title = IssueTitle::new(edit.title)?;
        Self::check_description(edit.description)?;
        let parent_id = Self::check_parent(self.issue_type, edit.parent, self.project_id)?;
        let labels = Labels::new(edit.labels)?;
        let start_date = edit.start_date.map(IssueDate::parse).transpose()?;
        let due_date = edit.due_date.map(IssueDate::parse).transpose()?;
        if let (Some(start), Some(due)) = (start_date, due_date)
            && start > due
        {
            return Err(IssueViolation::StartAfterDue);
        }
        let points = edit.points.map(IssuePoints::new);
        if self.issue_type == IssueType::Epic && points.is_some() {
            return Err(IssueViolation::EpicWithPoints);
        }
        if edit.sprint.is_some() {
            self.check_sprint()?;
        }
        if edit.version.is_some() {
            self.check_version()?;
        }
        let blockers = match edit.blockers {
            Some(blockers) => self.check_blockers(blockers)?,
            None => self.blockers.clone(),
        };

        let mut changes = Vec::new();
        let mut change = |field: IssueField, old: Option<String>, new: Option<String>| {
            if old != new {
                let (old, new) = if field.keeps_values() {
                    (old, new)
                } else {
                    (None, None)
                };
                changes.push(FieldChange { field, old, new });
            }
        };
        change(
            IssueField::Title,
            Some(self.title.as_str().to_owned()),
            Some(title.as_str().to_owned()),
        );
        change(
            IssueField::Description,
            self.description.clone(),
            edit.description.map(str::to_owned),
        );
        change(
            IssueField::Assignee,
            self.assignee_id.map(|account| account.as_id().to_string()),
            edit.assignee.map(|account| account.as_id().to_string()),
        );
        change(
            IssueField::Priority,
            self.priority.map(|priority| priority.as_str().to_owned()),
            edit.priority.map(|priority| priority.as_str().to_owned()),
        );
        change(
            IssueField::Points,
            self.points.map(|points| points.to_string()),
            points.map(|points| points.to_string()),
        );
        change(
            IssueField::Parent,
            self.parent_id.map(|parent| parent.as_id().to_string()),
            parent_id.map(|parent| parent.as_id().to_string()),
        );
        change(
            IssueField::StartDate,
            self.start_date.map(|date| date.to_string()),
            start_date.map(|date| date.to_string()),
        );
        change(
            IssueField::DueDate,
            self.due_date.map(|date| date.to_string()),
            due_date.map(|date| date.to_string()),
        );
        change(
            IssueField::Sprint,
            self.sprint_id.map(|sprint| sprint.as_id().to_string()),
            edit.sprint.map(|sprint| sprint.as_id().to_string()),
        );
        change(
            IssueField::Version,
            self.version_id.map(|version| version.as_id().to_string()),
            edit.version.map(|version| version.as_id().to_string()),
        );
        // Compared as collections, not as one text: two different sets
        // could read the same once joined (E4-2).
        if self.labels != labels {
            changes.push(FieldChange {
                field: IssueField::Labels,
                old: self.labels.joined(),
                new: labels.joined(),
            });
        }
        change_of_blockers(&mut changes, &self.blockers, &blockers);

        if changes.is_empty() {
            return Ok(EditOutcome {
                issue: self.clone(),
                changes,
            });
        }
        let issue = Issue {
            title,
            description: edit.description.map(str::to_owned),
            parent_id,
            assignee_id: edit.assignee,
            priority: edit.priority,
            points,
            labels,
            start_date,
            due_date,
            sprint_id: edit.sprint,
            version_id: edit.version,
            blockers,
            // Never back in time, even if the clock was set back.
            updated_at: now.max(self.updated_at),
            revision: self.revision + 1,
            ..self.clone()
        };
        Ok(EditOutcome { issue, changes })
    }

    /// Any Markdown is a description, as long as both engines can keep it.
    fn check_description(description: Option<&str>) -> Result<(), IssueViolation> {
        if description.is_none_or(is_storable) {
            Ok(())
        } else {
            Err(IssueViolation::DescriptionInvalidCharacter)
        }
    }

    /// The issues that block it are others of its project (E4-9, D78).
    fn check_blockers(&self, blockers: &[Issue]) -> Result<Blockers, IssueViolation> {
        if blockers.iter().any(|blocker| blocker.id == self.id) {
            return Err(IssueViolation::BlockedByItself);
        }
        if blockers
            .iter()
            .any(|blocker| blocker.project_id != self.project_id)
        {
            return Err(IssueViolation::BlockerNotFound);
        }
        Blockers::new(blockers.iter().map(Issue::id).collect())
    }

    /// The hierarchy: epic → story, task or bug → subtask.
    fn check_parent(
        issue_type: IssueType,
        parent: Option<&Issue>,
        project: ProjectId,
    ) -> Result<Option<IssueId>, IssueViolation> {
        let Some(parent) = parent else {
            return match issue_type {
                IssueType::Subtask => Err(IssueViolation::SubtaskWithoutParent),
                _ => Ok(None),
            };
        };
        if parent.project_id != project {
            return Err(IssueViolation::ParentNotFound);
        }
        match (issue_type, parent.issue_type) {
            (IssueType::Epic, _) => Err(IssueViolation::EpicWithParent),
            (IssueType::Subtask, IssueType::Epic | IssueType::Subtask) => {
                Err(IssueViolation::SubtaskParentNotAllowed)
            }
            (IssueType::Subtask, _) | (_, IssueType::Epic) => Ok(Some(parent.id)),
            (_, _) => Err(IssueViolation::ParentNotEpic),
        }
    }

    /// The issue in another status, at its next revision, with every other
    /// field as it is (E4-3). Only a planned move calls it
    /// ([`super::IssueTransition::applied_to`]), which checks first that the
    /// issue is still in the status it leaves. It is updated at `now`, the
    /// moment the move was planned, unless an edit saved after that moment
    /// is already stored: the last update never goes back in time.
    pub(super) fn moved(&self, status: StatusId, now: Timestamp) -> Self {
        Self {
            status_id: status,
            updated_at: now.max(self.updated_at),
            revision: self.revision + 1,
            ..self.clone()
        }
    }

    /// Whether the issue takes a sprint of its own (E6-2, D55): a story, a
    /// task or a bug does; an epic is in none and a subtask is where its
    /// parent is. The use case asks it before asking planning about the
    /// sprint, so that the rule of the type answers first.
    pub fn check_sprint(&self) -> Result<(), IssueViolation> {
        match self.issue_type {
            IssueType::Epic => Err(IssueViolation::EpicWithSprint),
            IssueType::Subtask => Err(IssueViolation::SubtaskWithSprint),
            IssueType::Story | IssueType::Task | IssueType::Bug => Ok(()),
        }
    }

    /// The issue in another sprint, or in the backlog, at its next revision
    /// (E6-3, D56): what closing a sprint does to an unfinished issue. Its
    /// last update never goes back in time.
    pub(super) fn replanned(&self, sprint: Option<SprintId>, now: Timestamp) -> Self {
        Self {
            sprint_id: sprint,
            updated_at: now.max(self.updated_at),
            revision: self.revision + 1,
            ..self.clone()
        }
    }

    /// Whether the issue takes a version of its own (E7-1, D84): every one
    /// but a subtask, which goes in that of its parent. The use case asks it
    /// before asking planning, so that the rule of the type answers first.
    pub fn check_version(&self) -> Result<(), IssueViolation> {
        match self.issue_type {
            IssueType::Subtask => Err(IssueViolation::SubtaskWithVersion),
            IssueType::Epic | IssueType::Story | IssueType::Task | IssueType::Bug => Ok(()),
        }
    }

    /// The issue in another version, or in none, at its next revision (E7-1,
    /// D84): what releasing a version does to an open issue. Its last update
    /// never goes back in time.
    pub(super) fn reversioned(&self, version: Option<VersionId>, now: Timestamp) -> Self {
        Self {
            version_id: version,
            updated_at: now.max(self.updated_at),
            revision: self.revision + 1,
            ..self.clone()
        }
    }

    /// Reorders the issue without changing its revision or last update.
    pub(crate) fn ranked(&self, rank: Rank) -> Self {
        Self {
            rank,
            ..self.clone()
        }
    }

    /// Rebuilds an issue already stored, as an adapter reads it. It does not
    /// check the rules again: they were checked when it was created.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: IssueId,
        project_id: ProjectId,
        organization_id: OrganizationId,
        number: IssueNumber,
        issue_type: IssueType,
        title: IssueTitle,
        description: Option<String>,
        status_id: StatusId,
        parent_id: Option<IssueId>,
        assignee_id: Option<AccountId>,
        priority: Option<Priority>,
        points: Option<IssuePoints>,
        labels: Labels,
        start_date: Option<IssueDate>,
        due_date: Option<IssueDate>,
        sprint_id: Option<SprintId>,
        reporter_id: AccountId,
        created_at: Timestamp,
        updated_at: Timestamp,
        revision: u64,
        rank: Rank,
    ) -> Self {
        Self {
            id,
            project_id,
            organization_id,
            number,
            issue_type,
            title,
            description,
            status_id,
            parent_id,
            assignee_id,
            priority,
            points,
            labels,
            start_date,
            due_date,
            sprint_id,
            reporter_id,
            created_at,
            updated_at,
            revision,
            rank,
            version_id: None,
            blockers: Blockers::default(),
        }
    }

    /// The issue read from the storage, in the version it was stored (E7-1,
    /// D84).
    #[must_use]
    pub fn with_version(self, version_id: Option<VersionId>) -> Self {
        Self { version_id, ..self }
    }

    /// The issue read from the storage, with the issues that block it as
    /// they were stored (E4-9, D78).
    #[must_use]
    pub fn with_blockers(self, blockers: Blockers) -> Self {
        Self { blockers, ..self }
    }

    pub fn id(&self) -> IssueId {
        self.id
    }

    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    pub fn number(&self) -> IssueNumber {
        self.number
    }

    /// Its key, with the current key of its project.
    pub fn key(&self, project_key: &ProjectKey) -> IssueKey {
        IssueKey::new(project_key.clone(), self.number)
    }

    pub fn issue_type(&self) -> IssueType {
        self.issue_type
    }

    pub fn title(&self) -> &IssueTitle {
        &self.title
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn status_id(&self) -> StatusId {
        self.status_id
    }

    pub fn parent_id(&self) -> Option<IssueId> {
        self.parent_id
    }

    /// Who works on it (E4-2).
    pub fn assignee_id(&self) -> Option<AccountId> {
        self.assignee_id
    }

    pub fn priority(&self) -> Option<Priority> {
        self.priority
    }

    /// An epic has none (E4-2).
    pub fn points(&self) -> Option<IssuePoints> {
        self.points
    }

    pub fn labels(&self) -> &[super::fields::Label] {
        self.labels.as_slice()
    }

    pub fn start_date(&self) -> Option<IssueDate> {
        self.start_date
    }

    pub fn due_date(&self) -> Option<IssueDate> {
        self.due_date
    }

    /// Its sprint (E6-2, D55). A subtask has none of its own: it is where
    /// its parent is.
    pub fn sprint_id(&self) -> Option<SprintId> {
        self.sprint_id
    }

    /// The version it is delivered in (E7-1, D84). A subtask has none of its
    /// own: it goes in that of its parent.
    pub fn version_id(&self) -> Option<VersionId> {
        self.version_id
    }

    /// Who created it.
    pub fn reporter_id(&self) -> AccountId {
        self.reporter_id
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn rank(&self) -> &Rank {
        &self.rank
    }

    /// The issues that must be done before it, in the order they were
    /// created (E4-9, D78).
    pub fn blockers(&self) -> &[IssueId] {
        self.blockers.as_slice()
    }
}

/// The change of the issues that block another, if they are others.
fn change_of_blockers(changes: &mut Vec<FieldChange>, old: &Blockers, new: &Blockers) {
    if old != new {
        changes.push(FieldChange {
            field: IssueField::BlockedBy,
            old: old.joined(),
            new: new.joined(),
        });
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }

    fn rank() -> Rank {
        Rank::between(None, None).unwrap()
    }

    fn creation() -> Creation {
        Creation {
            event_id: id(),
            actor: AccountId::new(id()),
            now: Timestamp::UNIX_EPOCH,
        }
    }

    struct Project {
        id: ProjectId,
        organization: OrganizationId,
        key: ProjectKey,
        status: Status,
    }

    impl Project {
        fn new() -> Self {
            Self {
                id: ProjectId::new(id()),
                organization: OrganizationId::new(id()),
                key: ProjectKey::new("PC"),
                status: Status {
                    id: StatusId::new(id()),
                    name: "Por hacer".to_owned(),
                },
            }
        }

        fn create(
            &self,
            issue_type: IssueType,
            parent: Option<&Issue>,
        ) -> Result<IssueDraft, IssueViolation> {
            Issue::create(
                NewIssue {
                    id: IssueId::new(id()),
                    project_id: self.id,
                    organization_id: self.organization,
                    project_key: &self.key,
                    issue_type,
                    title: "Publicar la aplicación",
                    description: None,
                    parent,
                    status: &self.status,
                },
                creation(),
            )
        }

        fn issue(&self, issue_type: IssueType, parent: Option<&Issue>) -> Issue {
            self.create(issue_type, parent)
                .unwrap()
                .numbered(IssueNumber::FIRST, rank())
                .0
        }
    }

    #[test]
    fn the_hierarchy_is_epic_then_story_task_or_bug_then_subtask() {
        use IssueType::{Bug, Epic, Story, Subtask, Task};
        use IssueViolation::{
            EpicWithParent, ParentNotEpic, SubtaskParentNotAllowed, SubtaskWithoutParent,
        };
        let project = Project::new();
        let epic = project.issue(Epic, None);
        let story = project.issue(Story, Some(&epic));
        let subtask = project.issue(Subtask, Some(&story));
        // Every type but the subtask may stand alone.
        for issue_type in [Epic, Story, Task, Bug] {
            assert!(project.create(issue_type, None).is_ok());
        }
        assert_eq!(
            project.create(Subtask, None).map(|_| ()),
            Err(SubtaskWithoutParent)
        );
        let expected = |child, parent: &Issue| match (child, parent.issue_type()) {
            (Epic, _) => Err(EpicWithParent),
            (Subtask, Epic | Subtask) => Err(SubtaskParentNotAllowed),
            (Subtask, _) | (_, Epic) => Ok(()),
            _ => Err(ParentNotEpic),
        };
        for parent in [&epic, &story, &subtask] {
            for child in IssueType::ALL {
                assert_eq!(
                    project.create(child, Some(parent)).map(|_| ()),
                    expected(child, parent),
                    "{child:?} under {:?}",
                    parent.issue_type()
                );
            }
        }
    }

    #[test]
    fn a_parent_of_another_project_is_not_found() {
        let project = Project::new();
        let epic = Project::new().issue(IssueType::Epic, None);
        assert_eq!(
            project.create(IssueType::Story, Some(&epic)).map(|_| ()),
            Err(IssueViolation::ParentNotFound)
        );
    }

    #[test]
    fn the_key_is_the_project_key_and_the_number() {
        let key = IssueKey::new(ProjectKey::new("PC"), IssueNumber::new(12).unwrap());
        assert_eq!(key.to_string(), "PC-12");
        assert_eq!(IssueNumber::new(0), None);
    }

    fn later() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-21T10:00:00Z").unwrap()
    }

    fn edit_of<'a>(issue: &'a Issue, labels: &'a [String]) -> IssueEdit<'a> {
        IssueEdit {
            title: issue.title().as_str(),
            description: issue.description(),
            assignee: issue.assignee_id(),
            priority: issue.priority(),
            points: issue.points().map(IssuePoints::get),
            parent: None,
            labels,
            start_date: None,
            due_date: None,
            sprint: issue.sprint_id(),
            version: issue.version_id(),
            blockers: None,
        }
    }

    /// Two servers may have clocks apart: the instant of the last change
    /// never goes back.
    #[test]
    fn an_edit_with_a_clock_behind_keeps_the_last_instant() {
        let project = Project::new();
        let issue = project.issue(IssueType::Task, None);
        let titled = |title, issue: &Issue, now| {
            let edit = IssueEdit {
                title,
                ..edit_of(issue, &[])
            };
            issue.edit(edit, now).unwrap().issue
        };
        let edited = titled("Primer título", &issue, later());
        let again = titled("Segundo título", &edited, Timestamp::UNIX_EPOCH);
        assert_eq!(again.title().as_str(), "Segundo título");
        assert_eq!(again.updated_at(), later());
    }

    #[test]
    fn an_edit_sets_every_field_and_raises_the_revision() {
        let project = Project::new();
        let issue = project.issue(IssueType::Task, None);
        let epic = project.issue(IssueType::Epic, None);
        let labels = vec!["backend".to_owned(), "Urgente".to_owned()];
        let assignee = AccountId::new(id());
        let sprint = SprintId::new(id());
        let outcome = issue
            .edit(
                IssueEdit {
                    title: "Publicar la aplicación en producción",
                    description: Some("Con los datos de producción"),
                    assignee: Some(assignee),
                    priority: Some(Priority::High),
                    points: Some(5),
                    parent: Some(&epic),
                    labels: &labels,
                    start_date: Some("2026-12-01"),
                    due_date: Some("2026-12-31"),
                    sprint: Some(sprint),
                    version: None,
                    blockers: None,
                },
                later(),
            )
            .unwrap();
        let edited = outcome.issue;
        assert_eq!(edited.revision(), 2);
        assert_eq!(edited.updated_at(), later());
        assert_eq!(edited.assignee_id(), Some(assignee));
        assert_eq!(edited.priority(), Some(Priority::High));
        assert_eq!(edited.points().map(IssuePoints::get), Some(5));
        assert_eq!(edited.parent_id(), Some(epic.id()));
        assert_eq!(edited.labels().len(), 2);
        assert_eq!(edited.start_date().unwrap().to_string(), "2026-12-01");
        assert_eq!(edited.due_date().unwrap().to_string(), "2026-12-31");
        assert_eq!(edited.sprint_id(), Some(sprint));
        assert_eq!(outcome.changes.len(), 10, "{:?}", outcome.changes);
        let fields: Vec<IssueField> = outcome.changes.iter().map(|change| change.field).collect();
        assert_eq!(
            fields,
            vec![
                IssueField::Title,
                IssueField::Description,
                IssueField::Assignee,
                IssueField::Priority,
                IssueField::Points,
                IssueField::Parent,
                IssueField::StartDate,
                IssueField::DueDate,
                IssueField::Sprint,
                IssueField::Labels,
            ]
        );
    }

    #[test]
    fn an_edit_without_changes_keeps_the_revision() {
        let project = Project::new();
        let issue = project.issue(IssueType::Task, None);
        let labels: Vec<String> = Vec::new();
        let outcome = issue.edit(edit_of(&issue, &labels), later()).unwrap();
        assert_eq!(outcome.changes, Vec::new());
        assert_eq!(outcome.issue, issue);
        assert_eq!(outcome.issue.revision(), 1);
    }

    #[test]
    fn an_epic_has_no_points() {
        let project = Project::new();
        let epic = project.issue(IssueType::Epic, None);
        let labels: Vec<String> = Vec::new();
        let outcome = epic.edit(
            IssueEdit {
                points: Some(3),
                ..edit_of(&epic, &labels)
            },
            later(),
        );
        assert_eq!(outcome, Err(IssueViolation::EpicWithPoints));
    }

    #[test]
    fn only_a_story_a_task_or_a_bug_has_a_sprint() {
        let project = Project::new();
        let epic = project.issue(IssueType::Epic, None);
        let story = project.issue(IssueType::Story, None);
        let subtask = project.issue(IssueType::Subtask, Some(&story));
        let labels: Vec<String> = Vec::new();
        let sprint = Some(SprintId::new(id()));
        let planned = |issue: &Issue| {
            issue
                .edit(
                    IssueEdit {
                        sprint,
                        version: None,
                        parent: None,
                        ..edit_of(issue, &labels)
                    },
                    later(),
                )
                .map(|outcome| outcome.issue.sprint_id())
        };
        assert_eq!(planned(&epic), Err(IssueViolation::EpicWithSprint));
        assert_eq!(
            subtask.edit(
                IssueEdit {
                    sprint,
                    version: None,
                    parent: Some(&story),
                    ..edit_of(&subtask, &labels)
                },
                later(),
            ),
            Err(IssueViolation::SubtaskWithSprint)
        );
        for issue_type in [IssueType::Story, IssueType::Task, IssueType::Bug] {
            assert_eq!(planned(&project.issue(issue_type, None)), Ok(sprint));
        }
    }

    #[test]
    fn the_start_date_is_not_after_the_due_date() {
        let project = Project::new();
        let issue = project.issue(IssueType::Task, None);
        let labels: Vec<String> = Vec::new();
        let outcome = issue.edit(
            IssueEdit {
                start_date: Some("2026-12-31"),
                due_date: Some("2026-12-01"),
                ..edit_of(&issue, &labels)
            },
            later(),
        );
        assert_eq!(outcome, Err(IssueViolation::StartAfterDue));
    }

    #[test]
    fn a_malformed_date_is_refused() {
        let project = Project::new();
        let issue = project.issue(IssueType::Task, None);
        let labels: Vec<String> = Vec::new();
        let outcome = issue.edit(
            IssueEdit {
                due_date: Some("31/12/2026"),
                ..edit_of(&issue, &labels)
            },
            later(),
        );
        assert_eq!(outcome, Err(IssueViolation::Date(DateViolation::Malformed)));
    }

    #[test]
    fn a_label_with_a_comma_is_refused() {
        let labels = vec!["backend, urgente".to_owned()];
        assert_eq!(Labels::new(&labels), Err(LabelViolation::InvalidCharacter));
    }

    #[test]
    fn labels_repeat_without_distinguishing_case_even_with_accents() {
        let labels = vec!["ÁREA".to_owned(), "área".to_owned()];
        assert_eq!(Labels::new(&labels), Err(LabelViolation::Repeated));
    }

    #[test]
    fn the_hierarchy_is_checked_again_when_editing() {
        let project = Project::new();
        let story = project.issue(IssueType::Story, None);
        let other_story = project.issue(IssueType::Story, None);
        let labels: Vec<String> = Vec::new();
        let outcome = story.edit(
            IssueEdit {
                parent: Some(&other_story),
                ..edit_of(&story, &labels)
            },
            later(),
        );
        assert_eq!(outcome, Err(IssueViolation::ParentNotEpic));
    }

    #[test]
    fn a_numbered_issue_and_its_event_agree() {
        let project = Project::new();
        let number = IssueNumber::new(3).unwrap();
        let (issue, event) = project
            .create(IssueType::Task, None)
            .unwrap()
            .numbered(number, rank());
        assert_eq!(issue.number(), number);
        assert_eq!(issue.revision(), 1);
        assert_eq!(issue.rank(), &rank());
        assert_eq!(issue.created_at(), issue.updated_at());
        let IssueEvent::IssueCreated {
            issue_id,
            key,
            status_id,
            ..
        } = event
        else {
            panic!("a creation emits IssueCreated")
        };
        assert_eq!(issue_id, issue.id());
        assert_eq!(key.to_string(), "PC-3");
        assert_eq!(status_id, issue.status_id());
    }
}
