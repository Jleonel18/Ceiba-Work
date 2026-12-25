//! Output ports of the issues module: traits the use cases depend on.
//!
//! Adapters implement them: in-memory ones for tests, SQL ones for
//! production, and the composition root bridges [`ProjectAccess`] to the
//! projects module and [`InitialStatus`] to the workflow module.
//!
//! I/O ports are asynchronous, declared as `fn -> impl Future + Send` like
//! in the other modules. The clock and the identifier generator are ports
//! too, but they are shared by every module, so their traits live in the
//! kernel.

use std::future::Future;

use ceiba_kernel::Id;

use crate::domain::{
    AccountId, Attachment, AttachmentId, Comment, Issue, IssueDeletion, IssueDraft, IssueEvent,
    IssueId, IssueTransition, OrganizationId, ProjectId, ProjectKey, RetireAnswer, RetirementMark,
    SprintId, SprintRelease, Status, StatusId, StatusRetirement, VersionId, VersionRelease,
    Watcher,
};
use ceiba_kernel::IdGenerator;
/// Failure of the storage behind a port (database down, disk full...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError {
    pub message: String,
}

/// What storing a new issue did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateOutcome {
    /// Boxed: the issue is much larger than the other answer.
    Created(Box<(Issue, IssueEvent)>),
    /// The status of the issue was retired (D42): nothing was stored and no
    /// number was spent.
    StatusRetired,
    /// The copy of the writers knows that this account may not write in the
    /// project any more (D46): nothing was stored and no number was spent.
    NotAWriter(AccountId),
    /// The parent of the issue is no longer seen: it was deleted since it
    /// was read (D48). Nothing was stored and no number was spent.
    ParentGone,
}

/// What storing an edit did (E4-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedEdit {
    /// Boxed: the issue is much larger than the other answer.
    Saved(Box<Issue>),
    /// The stored issue was not at the revision the edit was made from:
    /// someone else changed it meanwhile, and nothing was stored.
    Stale,
    /// The copy of the writers knows that this account may not write in the
    /// project any more (D46), and nothing was stored.
    NotAWriter(AccountId),
    /// The parent the issue keeps is no longer seen: it was deleted since it
    /// was read (D48). Nothing was stored.
    ParentGone,
    /// The sprint the issue goes to was closed meanwhile (E6-3, D56): its
    /// closing is recorded in this store. Nothing was stored.
    SprintClosed,
    /// The version the issue goes to was released meanwhile (E7-1, D84): it
    /// is recorded in this store. Nothing was stored.
    VersionReleased,
    /// An issue that blocks it is no longer seen: it was deleted since it
    /// was read (E4-9, D78). Nothing was stored.
    BlockerGone,
    /// The issues that would block it wait for it, directly or through
    /// others (E4-9, D78). Nothing was stored.
    BlockedInCircle,
}

/// What recording a released version did (E7-1, D84), as [`ReleasedSprint`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordedVersion {
    /// It is recorded, and these are the events of the issues that moved.
    Recorded(Vec<IssueEvent>),
    /// It was recorded before: nothing changed.
    AlreadyRecorded,
}

/// What releasing a closed sprint did (E6-3, D56).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleasedSprint {
    /// The closing is recorded, and these are the events of the issues
    /// that moved, stored with them; none when nothing was unfinished.
    Released(Vec<IssueEvent>),
    /// The closing of that sprint was recorded before: nothing changed.
    AlreadyReleased,
}

/// What storing a move or rank change did (E4-3, E5-4, D47, D54).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedTransition {
    /// The issue as it was stored, with every event emitted by the change.
    /// Boxed: much larger than the other answers.
    Moved(Box<(Issue, Vec<IssueEvent>)>),
    /// The stored issue is no longer in the status the move leaves (or is
    /// gone): someone moved it meanwhile, and nothing was stored.
    Stale,
    /// The status the issue goes to was retired (D42): nothing was stored.
    StatusRetired,
    /// The copy of the writers knows that this account may not write in the
    /// project any more (D46), and nothing was stored.
    NotAWriter(AccountId),
    /// No valid rank fits between the requested neighbours (D54).
    RankExhausted,
}

/// What storing a deletion did (E4-8, D48).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedDeletion {
    /// The issue is no longer seen, nor the subtasks deleted with it; these
    /// are their events, its own first.
    Deleted(Vec<IssueEvent>),
    /// The issue was not seen any more: deleted before. Nothing changed.
    Gone,
    /// An issue that is seen, and that the deletion did not plan, has it as
    /// parent: nothing changed.
    HasChildren,
    /// The copy of the writers knows that this account may not write in the
    /// project any more (D46), and nothing changed.
    NotAWriter(AccountId),
}

/// What storing a new comment did (E4-4, D49).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedComment {
    /// The comment as it was stored, with its `CommentAdded` event. Boxed:
    /// larger than the other answers.
    Saved(Box<(Comment, IssueEvent)>),
    /// The issue is no longer seen: it was deleted since it was read
    /// (D48). Nothing was stored.
    IssueGone,
    /// The copy of the writers knows that this account may not write in the
    /// project any more (D46): nothing was stored.
    NotAWriter(AccountId),
}

/// What storing a new attachment did (E4-6, D82).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedAttachment {
    /// The attachment as it was stored, with its `AttachmentAdded` event.
    Saved(Box<(Attachment, IssueEvent)>),
    /// The issue is no longer seen (D48). Nothing was stored.
    IssueGone,
    /// The issue has [`MAX_ATTACHMENTS`](crate::domain::MAX_ATTACHMENTS)
    /// already: nothing was stored.
    TooMany,
    /// With it, the files of the organization would weigh more than they
    /// may: nothing was stored.
    OrganizationFull,
    /// The copy of the writers knows that this account may not write in the
    /// project any more (D46): nothing was stored.
    NotAWriter(AccountId),
}

/// What removing an attachment did (E4-6, D82).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovedAttachment {
    /// It and its content are gone; this is its event.
    Removed(Box<IssueEvent>),
    /// The issue is no longer seen, or it no longer had the attachment.
    /// Nothing changed.
    Gone,
    /// The copy of the writers knows that this account may not write in the
    /// project any more (D46), and nothing changed.
    NotAWriter(AccountId),
}

/// What storing a watch preference did (E4-7, D50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedWatch {
    /// The watcher and its `IssueWatched` event were stored together.
    /// Boxed: much larger than the other answers.
    Watched(Box<IssueEvent>),
    /// The account was already watching; nothing changed.
    AlreadyWatching,
    /// The issue is no longer seen; nothing changed.
    IssueGone,
}

/// What removing a watch preference did (E4-7, D50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedUnwatch {
    /// The watcher was removed with its `IssueUnwatched` event.
    /// Boxed: much larger than the other answers.
    Unwatched(Box<IssueEvent>),
    /// The account was not watching; nothing changed.
    NotWatching,
    /// The issue is no longer seen; nothing changed.
    IssueGone,
}

/// Where the issues live, and the decisions about the statuses being
/// removed from the workflow (D42): both in the same store, so that
/// counting the issues of a status and deciding, or storing an issue and
/// looking at the decision about its status, happen in one transaction.
pub trait IssueRepository {
    /// Stores a new issue with the next number of its project, and the
    /// event it emits, in one transaction (D40): takes the number from the
    /// counter of the project (creating it with the first issue), numbers
    /// the draft with [`IssueDraft::numbered`], and stores the issue, the
    /// advanced counter and the event. Either all three are stored or none,
    /// so a failed creation spends no number; of two creations at the same
    /// time in the same project, each gets its own number. The counter only
    /// grows: a number is never given twice. A draft whose identifier is
    /// already stored is an error, and nothing is stored.
    ///
    /// In the same transaction it looks at the decision about the status of
    /// the issue: if it does not admit issues
    /// ([`StatusRetirement::admits_issues`]), nothing is stored (D42).
    /// Retiring a status and creating an issue in the same project never
    /// run at the same time: the second sees what the first stored.
    ///
    /// In the same transaction it looks at the copy of the writers of the
    /// project (D46): if it knows that one of `writers` may not write in
    /// it, nothing is stored and it answers [`CreateOutcome::NotAWriter`]
    /// with the first such account. A recording of the copy for that
    /// project waits for the save, so a refusal recorded after the check
    /// counts as after the save.
    fn create(
        &self,
        draft: IssueDraft,
        writers: &[AccountId],
    ) -> impl Future<Output = Result<CreateOutcome, StorageError>> + Send;

    /// Every issue of the project that is seen (not the deleted ones,
    /// E4-8), by number (D43).
    ///
    /// Every read and every save of the repository ignores the deleted
    /// issues (D48): `find` does not find them, `retire` does not count them,
    /// and an edit or a move of one answers as when its revision or its
    /// status no longer match. Creating or editing an issue whose parent is
    /// no longer seen stores nothing and answers `ParentGone`.
    fn list(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Vec<Issue>, StorageError>> + Send;

    /// The issue with that identifier, whatever its project.
    fn find(
        &self,
        issue: IssueId,
    ) -> impl Future<Output = Result<Option<Issue>, StorageError>> + Send;

    /// Stores the issue as it was edited and its events, in one
    /// transaction, only if the stored issue is still at
    /// `expected_revision` (E4-2). It is called only with an issue whose
    /// edit changed something and whose revision is one past the stored
    /// one; an edit that changes nothing never gets here: of two edits made from the same
    /// revision, exactly one is stored and the other answers
    /// [`SavedEdit::Stale`]. The labels of the issue are replaced by the
    /// ones it carries, and the events are stored with it; either all of
    /// that is stored or none.
    ///
    /// In the same transaction it looks at the copy of the writers of the
    /// project (D46): if it knows that one of `writers` may not write in
    /// it, nothing is stored and it answers [`SavedEdit::NotAWriter`] with
    /// the first such account. A stale revision is answered first.
    ///
    /// When the issues that block it change (E4-9, D78), it checks in the
    /// same transaction that they are seen and, with
    /// [`waits_in_circle`](crate::domain::waits_in_circle), that none waits
    /// for it: two edits of the same project that change blockers never run
    /// at the same time, nor with a deletion.
    fn edit(
        &self,
        issue: Issue,
        expected_revision: u64,
        events: &[IssueEvent],
        writers: &[AccountId],
    ) -> impl Future<Output = Result<SavedEdit, StorageError>> + Send;

    /// Moves or orders an issue (E4-3, E5-4, E6-4, D47, D54, D57), in one
    /// transaction. It resolves a requested neighbour among the issues of
    /// the project that are seen and asks
    /// [`IssueTransition::admits_neighbour`] whether it may be one, with
    /// the issue as stored and what it read of the neighbour
    /// ([`NeighbourFacts`](crate::domain::NeighbourFacts): its type,
    /// status and sprint; in the backlog view the neighbour is a story, a
    /// task or a bug in the same sprint). It finds the contiguous
    /// rank including deleted issues but excluding the issue being moved,
    /// and applies the calculated rank. It checks status retirement only
    /// when [`IssueTransition::changes_status`] is true. It stores the issue
    /// and all its events together. A stale issue or invalid neighbour stores
    /// nothing and answers [`SavedTransition::Stale`].
    ///
    /// In the same transaction it looks at the decision about the status
    /// the issue goes to, as [`IssueRepository::create`] does: if it does
    /// not admit issues, nothing is stored (D42). Moving an issue and
    /// retiring a status of the same project never run at the same time:
    /// the second sees what the first stored. And it looks at the copy of
    /// the writers of the project (D46), as [`IssueRepository::edit`] does.
    fn transition(
        &self,
        transition: IssueTransition,
        writers: &[AccountId],
    ) -> impl Future<Output = Result<SavedTransition, StorageError>> + Send;

    /// Deletes an issue (E4-8, D48), in one transaction, never at the same
    /// time as a creation, a move or a retirement in the same project: if
    /// the issue is still seen and every issue that is seen and has it as
    /// parent is planned ([`IssueDeletion::with_children`], E2-6), it marks
    /// it and those as deleted at [`IssueDeletion::occurred_at`] and stores
    /// their events. Otherwise nothing changes and it answers
    /// [`SavedDeletion::Gone`] or [`SavedDeletion::HasChildren`]. It looks
    /// at the copy of the writers of the project as an edit does (D46). The
    /// issues deleted no longer block any other, nor are blocked (E4-9,
    /// D78); the revision of the others does not change.
    fn delete(
        &self,
        deletion: IssueDeletion,
        writers: &[AccountId],
    ) -> impl Future<Output = Result<SavedDeletion, StorageError>> + Send;

    /// Refreshes what the copy of the writers knows of the account in the
    /// project (D46): asks `writers` whether the account may write there
    /// now, and records its answer, replacing what the copy knew. It holds the copy of that project alone from before asking
    /// until the answer is recorded: two refreshes of the project never
    /// overlap, so the one recorded last is also the one that asked last,
    /// and no save of the project runs meanwhile, so a save sees every
    /// answer recorded before it. Answers what was recorded. Repeating it
    /// changes nothing.
    fn refresh_writer<W: ProjectWriters + Sync>(
        &self,
        project: ProjectId,
        account: AccountId,
        writers: &W,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;

    /// Retires the status for `mark` if no issue of the project that is seen
    /// is in it, in one atomic operation (D42): if the stored decision
    /// settles the request ([`StatusRetirement::settles`]) it answers that
    /// and changes nothing; otherwise it counts the issues of the status,
    /// stores [`StatusRetirement::decide`] in place of the previous decision
    /// and answers it.
    fn retire(
        &self,
        project: ProjectId,
        status: StatusId,
        mark: RetirementMark,
    ) -> impl Future<Output = Result<RetireAnswer, StorageError>> + Send;

    /// Stores a comment of an issue and its `CommentAdded` event, in one
    /// transaction (E4-4, D49). The comment goes in only while the issue is
    /// still seen (D48): creating a comment and deleting the issue never run
    /// at the same time (a lock of the issue, or of the whole store), so the
    /// comment is stored before the deletion or refused as
    /// [`SavedComment::IssueGone`], never after it.
    /// It looks at the copy of the writers of the project (D46), as an edit
    /// does, and an issue that is not seen is answered first.
    fn add_comment(
        &self,
        comment: Comment,
        event: IssueEvent,
        writers: &[AccountId],
    ) -> impl Future<Output = Result<SavedComment, StorageError>> + Send;

    /// The comments of an issue that is seen, from the oldest to the newest:
    /// by their moment and, for a tie, by their identifier (D49). `None`
    /// when the issue is not seen, so a comment is never read from an issue
    /// deleted meanwhile.
    fn list_comments(
        &self,
        issue: IssueId,
    ) -> impl Future<Output = Result<Option<Vec<Comment>>, StorageError>> + Send;

    /// Stores a file of an issue, its content and its `AttachmentAdded`
    /// event, in one transaction (E4-6, D82). As [`Self::add_comment`], only
    /// while the issue is seen and looking at the copy of the writers; and
    /// only while the issue has less than
    /// [`MAX_ATTACHMENTS`](crate::domain::MAX_ATTACHMENTS), also when several
    /// are stored at the same time. With `room`, all the files of the
    /// organization together never weigh more than those bytes, counting
    /// those of deleted issues, which are still stored.
    fn add_attachment(
        &self,
        attachment: Attachment,
        content: &[u8],
        event: IssueEvent,
        writers: &[AccountId],
        room: Option<u64>,
    ) -> impl Future<Output = Result<SavedAttachment, StorageError>> + Send;

    /// The files of an issue that is seen, without their content, from the
    /// oldest to the newest as [`Self::list_comments`]. `None` when the
    /// issue is not seen.
    fn list_attachments(
        &self,
        issue: IssueId,
    ) -> impl Future<Output = Result<Option<Vec<Attachment>>, StorageError>> + Send;

    /// A file of an issue that is seen, with its content. `None` when the
    /// issue is not seen or the file is not one of its own.
    fn read_attachment(
        &self,
        issue: IssueId,
        attachment: AttachmentId,
    ) -> impl Future<Output = Result<Option<(Attachment, Vec<u8>)>, StorageError>> + Send;

    /// Deletes a file of an issue and its content, and stores its
    /// `AttachmentRemoved` event, in one transaction (E4-6, D82).
    fn remove_attachment(
        &self,
        attachment: AttachmentId,
        event: IssueEvent,
        writers: &[AccountId],
    ) -> impl Future<Output = Result<RemovedAttachment, StorageError>> + Send;

    /// Stores a watcher and its `IssueWatched` event atomically (E4-7,
    /// D50). An issue no longer seen is answered as [`SavedWatch::IssueGone`];
    /// an existing preference is idempotent and emits no event.
    fn watch(
        &self,
        watcher: Watcher,
        event: IssueEvent,
    ) -> impl Future<Output = Result<SavedWatch, StorageError>> + Send;

    /// Removes a watcher and stores its `IssueUnwatched` event atomically
    /// (E4-7, D50). An issue no longer seen is answered as
    /// [`SavedUnwatch::IssueGone`]; a missing preference is idempotent and
    /// emits no event.
    fn unwatch(
        &self,
        issue: IssueId,
        account: AccountId,
        event: IssueEvent,
    ) -> impl Future<Output = Result<SavedUnwatch, StorageError>> + Send;

    /// Watchers of an issue that is seen, oldest first and then by account
    /// identifier (D50). `None` when the issue is not seen.
    fn list_watchers(
        &self,
        issue: IssueId,
    ) -> impl Future<Output = Result<Option<Vec<Watcher>>, StorageError>> + Send;

    /// At most `limit` events that belong to the history of an issue that is
    /// seen, oldest first by occurrence time and then event identifier
    /// (D50), starting after the event `after` if given. Events at the same
    /// instant have no relative order guarantee. An `after` that is not an
    /// event of this issue's history gives an empty list. `None` when the
    /// issue is not seen.
    fn history(
        &self,
        issue: IssueId,
        after: Option<Id>,
        limit: usize,
    ) -> impl Future<Output = Result<Option<Vec<IssueEvent>>, StorageError>> + Send;

    /// Releases a closed sprint (E6-3, D56), in one transaction, never at
    /// the same time as a creation, a move or an edit that puts an issue in
    /// a sprint in the same project: records that the sprint is closed, so
    /// an edit stored after it answers [`SavedEdit::SprintClosed`] for an
    /// issue that would go to it, and moves every issue that is seen and
    /// [`SprintRelease::takes`] with [`SprintRelease::applied_to`], with an
    /// identifier of `ids` for each event, storing the issues and their
    /// events. A sprint whose closing is already recorded answers
    /// [`ReleasedSprint::AlreadyReleased`] and changes nothing, so a
    /// delivery repeated moves nothing twice (D29).
    ///
    /// [`IssueRepository::edit`] also looks at the closings recorded: an
    /// issue whose sprint changes to one recorded as closed is not stored.
    fn release_sprint<G: IdGenerator + Sync>(
        &self,
        release: SprintRelease,
        ids: &G,
    ) -> impl Future<Output = Result<ReleasedSprint, StorageError>> + Send;

    /// Records a released version (E7-1, D84), as
    /// [`IssueRepository::release_sprint`] does with a closed sprint: in one
    /// transaction it records the version, so an edit stored after it
    /// answers [`SavedEdit::VersionReleased`] for an issue that would go to
    /// it, and moves every issue [`VersionRelease::takes`] with
    /// [`VersionRelease::applied_to`]; to no version if the one chosen is
    /// recorded as released too. One already recorded changes nothing.
    fn release_version<G: IdGenerator + Sync>(
        &self,
        release: VersionRelease,
        ids: &G,
    ) -> impl Future<Output = Result<RecordedVersion, StorageError>> + Send;

    /// The decision about the status, if there is one.
    fn find_retirement(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> impl Future<Output = Result<Option<StatusRetirement>, StorageError>> + Send;
}

/// What an issue lets an account do, as the projects module decides it
/// from its table of permissions (D26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueAction {
    /// See the issues of the project: `ProjectAction::ViewProject` (D43).
    View,
    /// Create, edit and move issues: `ProjectAction::WriteIssues`.
    Write,
    /// Delete issues: `ProjectAction::DeleteIssues` (E4-8, D48).
    Delete,
}

/// The answer of the projects module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectPermission {
    /// The account may; this is the current key of the project, for the
    /// keys of its issues.
    Allowed { key: ProjectKey },
    /// The account may not work in the organization, or its role in the
    /// project does not allow the action.
    NotAllowed,
    /// No project of the organization has that identifier, or the account
    /// is not a member of it: the same answer, so nobody learns which
    /// projects exist (E2-2).
    NotFound,
}

/// Whether an account may do something in a project, and the key of the
/// project. Projects belong to the projects module, so this module asks it
/// through this port; the composition root implements it with
/// `CheckProjectPermission` (D26).
///
/// The answer is true when it is asked. The save that follows looks at the
/// copy of the writers of the project, in its own transaction (D46): once
/// the copy knows that someone lost the right to write, nothing of theirs
/// is saved. When the copy refuses, this is asked again, and if the answer
/// is now yes the copy was out of date: it is corrected and the save is
/// tried once more. What happens between the loss and the moment the copy
/// learns it counts as done before it (D40).
pub trait ProjectAccess {
    fn permission(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        project: ProjectId,
        action: IssueAction,
    ) -> impl Future<Output = Result<ProjectPermission, StorageError>> + Send;
}

/// Whether an account may write in the issues of a project now, as the
/// projects module decides it from its table of permissions (D26): the
/// source of the copy of the writers (D46). The composition root implements
/// it with `CheckProjectPermission`, in the organization of the project.
pub trait ProjectWriters {
    /// `false` also when the project does not exist any more.
    fn may_write(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}

/// The status a new issue of a project starts in: the first status of the
/// to-do group of its workflow, in the order of the workflow (D37, D40).
/// Statuses belong to the workflow module, so this module asks it through
/// this port; the composition root implements it with a query of that
/// module.
pub trait InitialStatus {
    /// `None` when the workflow of the project is not prepared yet: it is
    /// prepared in reaction to `ProjectCreated`, an instant after the
    /// project is created.
    fn of(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Option<Status>, StorageError>> + Send;
}

/// What a status is in the workflow of a project, as the workflow module
/// answers it (E4-3, D47).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusInWorkflow {
    /// A status of the workflow that issues may go to.
    Offered(Status),
    /// A status of the workflow that is being removed (D42): no issue goes
    /// to it, but issues may leave it.
    Retiring(Status),
    /// No status of the workflow of the project has that identifier, or the
    /// workflow is not prepared yet.
    Missing,
}

/// What a status is in the workflow of a project. Statuses belong to the
/// workflow module, so this module asks it through this port; the
/// composition root implements it with a query of that module, as
/// [`InitialStatus`].
pub trait WorkflowStatus {
    fn find(
        &self,
        project: ProjectId,
        status: StatusId,
    ) -> impl Future<Output = Result<StatusInWorkflow, StorageError>> + Send;
}

/// The statuses of the done group of the workflow of a project (E6-3,
/// D56): what an issue is in when it is finished. Statuses belong to the
/// workflow module, so this module asks it through this port; the
/// composition root implements it with a query of that module.
pub trait DoneStatuses {
    /// Empty when the workflow of the project is not prepared.
    fn of(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Vec<StatusId>, StorageError>> + Send;
}

/// The rule of a project about its subtasks (E2-6, D86). The rules belong to
/// the projects module, so this module asks it each time; the composition
/// root implements it with a query of that module.
pub trait ProjectRules {
    /// Whether deleting an issue deletes its subtasks with it.
    fn delete_with_subtasks(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<bool, StorageError>> + Send;
}

/// What a sprint is in the planning of a project, as the planning module
/// answers it (E6-2, D55).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintInPlanning {
    /// A planned or active sprint of the project: issues may go to it.
    Open,
    /// A closed sprint of the project: no issue goes to it any more.
    Closed,
    /// No sprint of the project has that identifier: it is of another
    /// project, or it does not exist.
    Missing,
}

/// What a sprint is in the planning of a project. Sprints belong to the
/// planning module, so this module asks it through this port; the
/// composition root implements it with a query of that module, as
/// [`WorkflowStatus`].
pub trait PlanningSprint {
    fn find(
        &self,
        project: ProjectId,
        sprint: SprintId,
    ) -> impl Future<Output = Result<SprintInPlanning, StorageError>> + Send;
}

/// What a version is in the planning of a project (E7-1, D84).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionInPlanning {
    /// An unreleased version of the project: issues may go to it.
    Open,
    /// A released version of the project: no issue goes to it any more.
    Released,
    /// No version of the project has that identifier.
    Missing,
}

/// What a version is in the planning of a project, which the composition
/// root answers with a query of the planning module, as [`PlanningSprint`].
pub trait PlanningVersion {
    fn find(
        &self,
        project: ProjectId,
        version: VersionId,
    ) -> impl Future<Output = Result<VersionInPlanning, StorageError>> + Send;
}

/// Tells the rest of the system about a stored event: other modules,
/// automation, real time and plugins.
pub trait EventPublisher {
    fn publish(&self, event: IssueEvent) -> impl Future<Output = Result<(), StorageError>> + Send;
}
