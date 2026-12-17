//! The delivery of stored events to their subscribers (D29): a task that
//! reads what each subscriber has not handled from the log and hands it to
//! them.

use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::time::Duration;

use ceiba_identity::domain::IdentityEvent;
use ceiba_integration::{
    IdentityOrganizationAccess, IssuesStatusRetirement, OrganizationStandingReaction,
    ProjectTemplateReaction, ProjectWritersReaction, ProjectsIssueAccess, SprintClosedReaction,
    StatusRemovalReaction, WorkflowDoneStatuses,
};
use ceiba_kernel::{
    DeliverPendingEvents, DeliveryError, EventHandler, EventInbox, HandlerError, Id, RetryPolicy,
    Subscription, SystemClock, UuidV7Generator,
};
use ceiba_planning::domain::SprintEvent;
use ceiba_projects::domain::ProjectEvent;
use ceiba_workflow::domain::WorkflowEvent;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::engine::Engine;
use crate::ports::DeliveryWaker;

/// The longest delivery waits for a wake-up before looking at the log
/// again: what bounds the delay of an event stored by another process, or
/// one whose handler failed (D29).
pub const DELIVERY_INTERVAL: Duration = Duration::from_secs(1);

/// How long a subscriber waits after a pass that could not read its
/// inbox, usually because the database does not answer: one
/// [`DELIVERY_INTERVAL`] after the first failure, twice as long after each
/// following one, never more than 30 seconds (D66). A wake-up still ends
/// the wait at once, and the first pass that works goes back to the
/// interval.
pub const DELIVERY_BACKOFF: RetryPolicy = RetryPolicy {
    first: DELIVERY_INTERVAL,
    max: Duration::from_secs(30),
};

/// An event of the log, named by its id in the logs of its failures (D64).
pub trait StoredEvent {
    fn event_id(&self) -> Id;
}

impl StoredEvent for IdentityEvent {
    fn event_id(&self) -> Id {
        self.id()
    }
}

impl StoredEvent for ProjectEvent {
    fn event_id(&self) -> Id {
        self.id()
    }
}

impl StoredEvent for WorkflowEvent {
    fn event_id(&self) -> Id {
        self.id()
    }
}

impl StoredEvent for SprintEvent {
    fn event_id(&self) -> Id {
        self.id()
    }
}

/// Logs every failure of the handler it wraps before returning it, with
/// the subscriber and the event's id: the kernel's pass only counts the
/// failures.
#[derive(Debug)]
pub struct ReportingHandler<H> {
    inner: H,
}

impl<H> ReportingHandler<H> {
    pub fn new(inner: H) -> Self {
        Self { inner }
    }
}

impl<E, H> EventHandler<E> for ReportingHandler<H>
where
    E: StoredEvent + Sync,
    H: EventHandler<E> + Sync,
{
    fn subscription(&self) -> Subscription {
        self.inner.subscription()
    }

    async fn handle(&self, event: &E) -> Result<(), HandlerError> {
        let result = self.inner.handle(event).await;
        if let Err(error) = &result {
            tracing::error!(
                subscriber = self.inner.subscription().name,
                event.id = %event.event_id(),
                error.message = %error.message,
                "subscriber failed"
            );
        }
        result
    }
}

/// One subscriber of the delivery: its inbox, its handler and when its
/// next pass is due.
struct Lane<E, I, H> {
    inbox: I,
    handler: H,
    /// The passes in a row that could not read the inbox.
    failures: u32,
    due: Instant,
    event: PhantomData<fn() -> E>,
}

impl<E, I, H> Lane<E, I, H>
where
    E: Send + Sync,
    I: EventInbox<E> + Sync,
    H: EventHandler<E> + Sync,
{
    /// One pass, which sets when the next one is due: at once only when
    /// this one delivered a whole batch, so there may be more; after
    /// [`DELIVERY_INTERVAL`] when it delivered less, so events that keep
    /// failing never make it spin. A pass that cannot read the inbox waits
    /// as [`DELIVERY_BACKOFF`] says and writes one line; the first pass that
    /// works again says so (D66).
    async fn pass(&mut self) {
        let batch = ceiba_kernel::DEFAULT_DELIVERY_BATCH;
        let delivered = DeliverPendingEvents::new(&self.inbox, &self.handler, &SystemClock, batch)
            .execute::<E>()
            .await;
        let subscriber = self.handler.subscription().name;
        let wait = match delivered {
            Ok(report) => {
                if self.failures > 0 {
                    tracing::info!(
                        subscriber,
                        failures = self.failures,
                        "delivering events resumed"
                    );
                    self.failures = 0;
                }
                if report.delivered == batch {
                    Duration::ZERO
                } else {
                    DELIVERY_INTERVAL
                }
            }
            Err(DeliveryError { message }) => {
                self.failures = self.failures.saturating_add(1);
                let wait = DELIVERY_BACKOFF.wait(self.failures);
                tracing::error!(
                    subscriber,
                    error.message = %message,
                    failures = self.failures,
                    retry_in_ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX),
                    "delivering events failed"
                );
                wait
            }
        };
        self.due = Instant::now() + wait;
    }
}

/// A [`Lane`] of any event type, so the lanes of all of them go in one
/// list.
trait AnyLane: Send {
    fn due(&self) -> Instant;
    fn pass(&mut self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

impl<E, I, H> AnyLane for Lane<E, I, H>
where
    E: Send + Sync + 'static,
    I: EventInbox<E> + Send + Sync,
    H: EventHandler<E> + Send + Sync,
{
    fn due(&self) -> Instant {
        self.due
    }

    fn pass(&mut self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(Lane::pass(self))
    }
}

/// The subscribers one delivery task serves, each with its own pace.
#[derive(Default)]
pub struct DeliveryLanes {
    lanes: Vec<Box<dyn AnyLane>>,
}

// By hand: the lanes are trait objects, which have no `Debug`.
impl fmt::Debug for DeliveryLanes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DeliveryLanes")
            .field("lanes", &self.lanes.len())
            .finish()
    }
}

impl DeliveryLanes {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the subscriber `handler`, which reads its events from `inbox`.
    #[must_use]
    pub fn with<E, I, H>(mut self, inbox: I, handler: H) -> Self
    where
        E: Send + Sync + 'static,
        I: EventInbox<E> + Send + Sync + 'static,
        H: EventHandler<E> + Send + Sync + 'static,
    {
        self.lanes.push(Box::new(Lane {
            inbox,
            handler,
            failures: 0,
            due: Instant::now(),
            event: PhantomData,
        }));
        self
    }

    /// Runs a pass of every subscriber now, then, forever, the pass of each
    /// one whenever it is due, and of all of them whenever `waker` is woken.
    /// One subscriber's backlog or failures never delay the others.
    pub async fn run(mut self, waker: DeliveryWaker) {
        let mut woken = true;
        loop {
            let now = Instant::now();
            for lane in &mut self.lanes {
                if woken || lane.due() <= now {
                    lane.pass().await;
                }
            }
            let next = self
                .lanes
                .iter()
                .map(|lane| lane.due())
                .min()
                .unwrap_or_else(|| Instant::now() + DELIVERY_INTERVAL);
            woken = tokio::select! {
                () = waker.notified() => true,
                () = tokio::time::sleep_until(next) => false,
            };
        }
    }
}

/// Delivers the stored events of identity, projects and workflow to the
/// subscribers shared by the server and desktop (D25, D29, D37, D42, D46,
/// D56), with [`DeliveryLanes`]: a pass of each subscriber now, then
/// whenever `waker` is woken or its wait has passed, whichever comes first.
/// A pass that delivered a whole batch is followed by another at once, one
/// that delivered less waits [`DELIVERY_INTERVAL`], and one that could not
/// read the storage waits as [`DELIVERY_BACKOFF`] says (D66).
///
/// A failure is logged and never stops the task: the event stays pending
/// and a later pass tries again.
pub fn spawn_event_delivery<E: Engine>(storage: &E, waker: DeliveryWaker) -> JoinHandle<()> {
    let access = IdentityOrganizationAccess::new(storage.accounts(), storage.organizations());
    let standing = ReportingHandler::new(OrganizationStandingReaction::new(
        storage.projects(),
        access,
        waker.clone(),
        SystemClock,
        UuidV7Generator::new(SystemClock),
    ));
    let workflow = ReportingHandler::new(ProjectTemplateReaction::new(
        storage.workflows(),
        waker.clone(),
        SystemClock,
        UuidV7Generator::new(SystemClock),
    ));
    let removal = ReportingHandler::new(StatusRemovalReaction::new(
        storage.workflows(),
        IssuesStatusRetirement::new(storage.issues()),
        waker.clone(),
        SystemClock,
        UuidV7Generator::new(SystemClock),
    ));
    // The question goes through its reserved pool: the refresh asks while
    // it holds the project's copy, and saves waiting for that copy may hold
    // every connection of the main pool (D46).
    let asking = storage.for_writer_questions();
    let writers = ReportingHandler::new(ProjectWritersReaction::new(
        storage.issues(),
        ProjectsIssueAccess::new(
            asking.projects(),
            IdentityOrganizationAccess::new(asking.accounts(), asking.organizations()),
        ),
    ));
    // The unfinished issues of a closed sprint (E6-3, D56).
    let closed_sprints = ReportingHandler::new(SprintClosedReaction::new(
        storage.issues(),
        WorkflowDoneStatuses::new(storage.workflows()),
        waker.clone(),
        UuidV7Generator::new(SystemClock),
    ));
    let lanes = DeliveryLanes::new()
        .with::<IdentityEvent, _, _>(storage.event_inbox(), standing)
        .with::<ProjectEvent, _, _>(storage.event_inbox(), workflow)
        .with::<WorkflowEvent, _, _>(storage.event_inbox(), removal)
        .with::<ProjectEvent, _, _>(storage.event_inbox(), writers)
        .with::<SprintEvent, _, _>(storage.event_inbox(), closed_sprints);
    tokio::spawn(lanes.run(waker))
}
