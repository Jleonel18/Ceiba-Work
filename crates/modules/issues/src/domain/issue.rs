use std::fmt;

use ceiba_kernel::{Id, Timestamp};

use super::events::IssueEvent;
use super::references::{AccountId, OrganizationId, ProjectId, ProjectKey, Status, StatusId};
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

/// Why an issue cannot be created as asked (E4-1, D40).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueViolation {
    Title(TitleViolation),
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

    /// The status the issue starts in, whose retirement decision the
    /// repository looks at when it stores it (D42).
    pub fn status_id(&self) -> StatusId {
        self.status.id
    }

    /// The issue with its number, and the `IssueCreated` event to store
    /// with it.
    pub fn numbered(self, number: IssueNumber) -> (Issue, IssueEvent) {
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
            reporter_id: self.creation.actor,
            created_at: self.creation.now,
            updated_at: self.creation.now,
            revision: 1,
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
    reporter_id: AccountId,
    created_at: Timestamp,
    updated_at: Timestamp,
    /// Starts at 1; it will grow with every edit (E4-2).
    revision: u64,
}

impl Issue {
    /// Checks a new issue against the rules of the domain (D40). The issue
    /// starts in the status given, with its creator as reporter, created
    /// and updated now, at revision 1; the repository numbers it when it
    /// stores it.
    pub fn create(new: NewIssue<'_>, creation: Creation) -> Result<IssueDraft, IssueViolation> {
        let title = IssueTitle::new(new.title)?;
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
        reporter_id: AccountId,
        created_at: Timestamp,
        updated_at: Timestamp,
        revision: u64,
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
            reporter_id,
            created_at,
            updated_at,
            revision,
        }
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
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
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
                .numbered(IssueNumber::FIRST)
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

    #[test]
    fn a_numbered_issue_and_its_event_agree() {
        let project = Project::new();
        let number = IssueNumber::new(3).unwrap();
        let (issue, event) = project
            .create(IssueType::Task, None)
            .unwrap()
            .numbered(number);
        assert_eq!(issue.number(), number);
        assert_eq!(issue.revision(), 1);
        assert_eq!(issue.created_at(), issue.updated_at());
        let IssueEvent::IssueCreated {
            issue_id,
            key,
            status_id,
            ..
        } = event;
        assert_eq!(issue_id, issue.id());
        assert_eq!(key.to_string(), "PC-3");
        assert_eq!(status_id, issue.status_id());
    }
}
