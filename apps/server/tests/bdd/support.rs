//! Test doubles of the ports the scenarios need to control or observe. The
//! in-memory adapters live in `ceiba_identity::testing` and
//! `ceiba_projects::testing`.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use ceiba_identity::application::ports as identity_ports;
use ceiba_identity::domain::{AccountId as IdentityAccountId, IdentityEvent, TeamCode};
use ceiba_identity::testing::{InMemoryAccountRepository, InMemoryOrganizationRepository};
use ceiba_kernel::{Clock, EventHandler, HandlerError, Id, IdGenerator, Subscription, Timestamp};
use ceiba_projects::application::ports::{
    self as projects_ports, CreateProjectOutcome, DeleteProjectOutcome, ProjectRepository,
    SaveCodeOutcome, SaveDetailsOutcome, SaveMembersOutcome, StorageError,
};
use ceiba_projects::domain::{
    AccountId, Membership, MembershipChange, OrganizationId, OrganizationStanding, Project,
    ProjectCode, ProjectEvent, ProjectId, ProjectKey,
};
use ceiba_projects::testing::InMemoryProjectRepository;
use ceiba_server::{IdentityOrganizationAccess, OrganizationStandingReaction};

/// A clock that moves one second every time it is read, so every event of a
/// scenario happens at its own instant and "in the order they happened" is
/// well defined. Clones share the same time.
#[derive(Debug, Clone)]
pub struct TickingClock {
    millis: Arc<AtomicI64>,
}

impl Default for TickingClock {
    fn default() -> Self {
        let start = Timestamp::parse_rfc3339("2026-11-10T09:00:00Z").unwrap();
        Self {
            millis: Arc::new(AtomicI64::new(start.as_unix_millis())),
        }
    }
}

impl TickingClock {
    /// Puts the clock at `instant`: the next read returns it.
    pub fn set(&self, instant: Timestamp) {
        self.millis
            .store(instant.as_unix_millis(), Ordering::SeqCst);
    }
}

impl Clock for TickingClock {
    fn now(&self) -> Timestamp {
        let millis = self.millis.fetch_add(1000, Ordering::SeqCst);
        Timestamp::from_unix_millis(millis).unwrap()
    }
}

/// The clock of the delivery: it stands still until a scenario sets it, so
/// the instants of failures and retries are exactly the ones the scenario
/// says. Only [`DeliverPendingEvents`](ceiba_kernel::DeliverPendingEvents)
/// reads it; the use cases keep the [`TickingClock`].
#[derive(Debug, Clone)]
pub struct ControlledClock {
    millis: Arc<AtomicI64>,
}

impl Default for ControlledClock {
    fn default() -> Self {
        let start = Timestamp::parse_rfc3339("2026-11-10T12:00:00Z").unwrap();
        Self {
            millis: Arc::new(AtomicI64::new(start.as_unix_millis())),
        }
    }
}

impl ControlledClock {
    pub fn set(&self, instant: Timestamp) {
        self.millis
            .store(instant.as_unix_millis(), Ordering::SeqCst);
    }

    /// Moves the clock `duration` forward.
    pub fn advance(&self, duration: std::time::Duration) {
        self.set(self.now().saturating_add(duration));
    }
}

impl Clock for ControlledClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_unix_millis(self.millis.load(Ordering::SeqCst)).unwrap()
    }
}

/// Identifiers (UUID v7) timed by a [`TickingClock`], so they are unique
/// and grow with time.
#[derive(Debug, Clone)]
pub struct ClockIds {
    clock: TickingClock,
}

impl ClockIds {
    pub fn new(clock: &TickingClock) -> Self {
        Self {
            clock: clock.clone(),
        }
    }
}

impl IdGenerator for ClockIds {
    fn generate(&self) -> Id {
        Id::new_v7(self.clock.now())
    }
}

/// The team code of the organization of the scenario.
pub const TEAM_CODE: &str = "K7QM-2XRD-9TFA";

/// Always generates [`TEAM_CODE`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FixedTeamCodes;

impl identity_ports::TeamCodeGenerator for FixedTeamCodes {
    fn generate(&self) -> Result<TeamCode, identity_ports::SecurityError> {
        Ok(TeamCode::parse(TEAM_CODE).unwrap())
    }
}

/// Drops the events a use case announces: they are already stored, and the
/// scenarios read them from the storage.
#[derive(Debug, Clone, Copy, Default)]
pub struct DiscardedEvents;

impl identity_ports::EventPublisher for DiscardedEvents {
    async fn publish(&self, _event: IdentityEvent) -> Result<(), identity_ports::StorageError> {
        Ok(())
    }
}

impl projects_ports::EventPublisher for DiscardedEvents {
    async fn publish(&self, _event: ProjectEvent) -> Result<(), StorageError> {
        Ok(())
    }
}

/// The projects storage, failing every call while its switch is on: the
/// database being down.
#[derive(Debug, Clone)]
pub struct SwitchableProjects {
    inner: InMemoryProjectRepository,
    failing: Arc<AtomicBool>,
}

impl SwitchableProjects {
    pub fn new(inner: &InMemoryProjectRepository, failing: &Arc<AtomicBool>) -> Self {
        Self {
            inner: inner.clone(),
            failing: Arc::clone(failing),
        }
    }

    fn check(&self) -> Result<(), StorageError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(StorageError {
                message: "the projects storage is down".to_owned(),
            });
        }
        Ok(())
    }
}

impl ProjectRepository for SwitchableProjects {
    async fn save_new(
        &self,
        project: &Project,
        admin: &Membership,
        events: &[ProjectEvent],
    ) -> Result<CreateProjectOutcome, StorageError> {
        self.check()?;
        self.inner.save_new(project, admin, events).await
    }

    async fn find_by_id(&self, id: ProjectId) -> Result<Option<Project>, StorageError> {
        self.check()?;
        self.inner.find_by_id(id).await
    }

    async fn find_by_key(
        &self,
        organization: OrganizationId,
        key: &ProjectKey,
    ) -> Result<Option<Project>, StorageError> {
        self.check()?;
        self.inner.find_by_key(organization, key).await
    }

    async fn find_by_code(&self, code: &ProjectCode) -> Result<Option<Project>, StorageError> {
        self.check()?;
        self.inner.find_by_code(code).await
    }

    async fn was_removed_by_admin(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<bool, StorageError> {
        self.check()?;
        self.inner.was_removed_by_admin(project, account).await
    }

    async fn find_membership(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<Option<Membership>, StorageError> {
        self.check()?;
        self.inner.find_membership(project, account).await
    }

    async fn find_memberships(&self, project: ProjectId) -> Result<Vec<Membership>, StorageError> {
        self.check()?;
        self.inner.find_memberships(project).await
    }

    async fn find_projects_of_member(
        &self,
        organization: OrganizationId,
        account: AccountId,
    ) -> Result<Vec<(Project, Membership)>, StorageError> {
        self.check()?;
        self.inner
            .find_projects_of_member(organization, account)
            .await
    }

    async fn find_projects_of_organization(
        &self,
        organization: OrganizationId,
    ) -> Result<Vec<(Project, Vec<Membership>)>, StorageError> {
        self.check()?;
        self.inner.find_projects_of_organization(organization).await
    }

    async fn save_members(
        &self,
        project: &Project,
        changes: &[MembershipChange],
        events: &[ProjectEvent],
        authority: Option<&Membership>,
    ) -> Result<SaveMembersOutcome, StorageError> {
        self.check()?;
        self.inner
            .save_members(project, changes, events, authority)
            .await
    }

    async fn save_code(
        &self,
        project: &Project,
        events: &[ProjectEvent],
        authority: &Membership,
    ) -> Result<SaveCodeOutcome, StorageError> {
        self.check()?;
        self.inner.save_code(project, events, authority).await
    }

    async fn save_details(
        &self,
        project: &Project,
        events: &[ProjectEvent],
        authority: &Membership,
    ) -> Result<SaveDetailsOutcome, StorageError> {
        self.check()?;
        self.inner.save_details(project, events, authority).await
    }

    async fn delete(
        &self,
        project: &Project,
        event: &ProjectEvent,
        authority: &Membership,
    ) -> Result<DeleteProjectOutcome, StorageError> {
        self.check()?;
        self.inner.delete(project, event, authority).await
    }

    async fn save_standing(&self, standing: &OrganizationStanding) -> Result<(), StorageError> {
        self.check()?;
        self.inner.save_standing(standing).await
    }

    async fn find_standing(
        &self,
        organization: OrganizationId,
        account: AccountId,
    ) -> Result<Option<OrganizationStanding>, StorageError> {
        self.check()?;
        self.inner.find_standing(organization, account).await
    }
}

/// The reaction the server mounts, over the in-memory adapters of the
/// scenario.
pub type Reaction = OrganizationStandingReaction<
    SwitchableProjects,
    IdentityOrganizationAccess<InMemoryAccountRepository, InMemoryOrganizationRepository>,
    DiscardedEvents,
    TickingClock,
    ClockIds,
>;

/// What the subscriber received, in order, and the accounts whose
/// expulsion it must fail to react to.
#[derive(Debug, Default)]
pub struct Recorder {
    received: Mutex<Vec<&'static str>>,
    failing_expulsions: Mutex<HashSet<IdentityAccountId>>,
    /// While set, handling an event moves this clock forward by the
    /// duration: a reaction that takes time.
    handling_time: Mutex<Option<(ControlledClock, std::time::Duration)>>,
}

impl Recorder {
    /// The kinds of the events received so far, oldest first.
    pub fn received(&self) -> Vec<&'static str> {
        self.received.lock().unwrap().clone()
    }

    /// From now on the reaction to the expulsion of `account` works again.
    pub fn recover_expulsion_of(&self, account: IdentityAccountId) {
        self.failing_expulsions.lock().unwrap().remove(&account);
    }

    /// From now on every reaction takes `duration` of `clock`.
    pub fn take_time(&self, clock: &ControlledClock, duration: std::time::Duration) {
        *self.handling_time.lock().unwrap() = Some((clock.clone(), duration));
    }

    /// Forgets what was received, not what must fail.
    pub fn forget_received(&self) {
        self.received.lock().unwrap().clear();
    }

    /// From now on the reaction to the expulsion of `account` fails.
    pub fn fail_expulsion_of(&self, account: IdentityAccountId) {
        self.failing_expulsions.lock().unwrap().insert(account);
    }

    fn fails(&self, event: &IdentityEvent) -> bool {
        matches!(event, IdentityEvent::MemberExpelled { account_id, .. }
            if self.failing_expulsions.lock().unwrap().contains(account_id))
    }
}

/// The real reaction, which records the kinds it receives and can be told
/// to fail for the expulsion of an account.
pub struct RecordingHandler<'a, R> {
    pub inner: &'a R,
    pub recorder: &'a Recorder,
}

impl<R> EventHandler<IdentityEvent> for RecordingHandler<'_, R>
where
    R: EventHandler<IdentityEvent> + Sync,
{
    fn subscription(&self) -> Subscription {
        self.inner.subscription()
    }

    async fn handle(&self, event: &IdentityEvent) -> Result<(), HandlerError> {
        self.recorder.received.lock().unwrap().push(event.name());
        if let Some((clock, duration)) = self.recorder.handling_time.lock().unwrap().as_ref() {
            clock.advance(*duration);
        }
        if self.recorder.fails(event) {
            return Err(HandlerError {
                message: "the reaction was told to fail".to_owned(),
            });
        }
        self.inner.handle(event).await
    }
}
