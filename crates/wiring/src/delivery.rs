//! The delivery of stored events to their subscribers (D29): a task per
//! subscriber that reads what it has not handled from the log and hands it
//! to it.

use std::any::Any;
use std::fmt;
use std::future::{Future, poll_fn};
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::{Pin, pin};
use std::task::Poll;
use std::time::Duration;

use ceiba_identity::domain::IdentityEvent;
use ceiba_integration::{
    IdentityOrganizationAccess, IssueNotificationsReaction, IssuesStatusRetirement,
    OrganizationStandingReaction, ProjectTemplateReaction, ProjectWritersReaction,
    ProjectsIssueAccess, SprintClosedReaction, StatusRemovalReaction, VersionReleasedReaction,
    WorkflowDoneStatuses,
};
use ceiba_issues::domain::IssueEvent;
use ceiba_kernel::{
    DeliverPendingEvents, DeliveryError, EventHandler, EventInbox, HandlerError, Id, RetryPolicy,
    Subscription, SystemClock, UuidV7Generator,
};
use ceiba_planning::domain::{SprintEvent, VersionEvent};
use ceiba_projects::domain::ProjectEvent;
use ceiba_workflow::domain::WorkflowEvent;
use tokio::task::{JoinHandle, JoinSet};
use tracing::instrument::WithSubscriber;

use crate::engine::Engine;
use crate::ports::{DeliveryWaker, notifications_core};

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

impl StoredEvent for VersionEvent {
    fn event_id(&self) -> Id {
        self.id()
    }
}

impl StoredEvent for IssueEvent {
    fn event_id(&self) -> Id {
        self.id()
    }
}

/// Runs `future` and turns a panic inside it into its message, so a bug in
/// one subscriber does not end its deliveries for good.
async fn catch_panic<T>(future: impl Future<Output = T>) -> Result<T, String> {
    let mut future = pin!(future);
    poll_fn(move |context| {
        // Unwind safe: after a panic the future is never polled again.
        match catch_unwind(AssertUnwindSafe(|| future.as_mut().poll(context))) {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(value)) => Poll::Ready(Ok(value)),
            Err(panic) => Poll::Ready(Err(panic_message(panic.as_ref()))),
        }
    })
    .await
}

fn panic_message(panic: &(dyn Any + Send)) -> String {
    let text = panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message");
    format!("panicked: {text}")
}

/// Logs every failure of the handler it wraps before returning it, with
/// the subscriber and the event's id: the kernel's pass only counts the
/// failures. A handler that panics fails with that event, which is tried
/// again later like any other failure; the rest go on.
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
        let result = catch_panic(self.inner.handle(event))
            .await
            .unwrap_or_else(|message| Err(HandlerError { message }));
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

/// One subscriber of the delivery: its inbox, its handler and its failures.
struct Lane<E, I, H> {
    inbox: I,
    handler: H,
    /// The passes in a row that could not read the inbox.
    failures: u32,
    event: PhantomData<fn() -> E>,
}

impl<E, I, H> Lane<E, I, H>
where
    E: Send + Sync,
    I: EventInbox<E> + Sync,
    H: EventHandler<E> + Sync,
{
    /// One pass, which answers how long to wait for the next one: at once only when
    /// this one delivered a whole batch, so there may be more; after
    /// [`DELIVERY_INTERVAL`] when it delivered less, so events that keep
    /// failing never make it spin. A pass that cannot read the inbox waits
    /// as [`DELIVERY_BACKOFF`] says and writes one line; the first pass that
    /// works again says so (D66).
    async fn pass(&mut self) -> Duration {
        let batch = ceiba_kernel::DEFAULT_DELIVERY_BATCH;
        let pass = DeliverPendingEvents::new(&self.inbox, &self.handler, &SystemClock, batch);
        let delivered = catch_panic(pass.execute::<E>())
            .await
            .unwrap_or_else(|message| Err(DeliveryError { message }));
        let subscriber = self.handler.subscription().name;
        match delivered {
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
        }
    }

    /// A pass now, then, forever, another whenever the wait of the last one
    /// is over or something is published.
    async fn serve(mut self, waker: DeliveryWaker) {
        let mut wake_ups = waker.subscribe();
        // Only the subscription stays, which keeps the waker by itself.
        drop(waker);
        loop {
            let wait = self.pass().await;
            tokio::select! {
                () = wake_ups.notified() => {}
                () = tokio::time::sleep(wait) => {}
            }
        }
    }
}

/// A [`Lane`] of any event type, so the lanes of all of them go in one
/// list.
trait AnyLane: Send {
    fn serve(self: Box<Self>, waker: DeliveryWaker) -> Pin<Box<dyn Future<Output = ()> + Send>>;
}

impl<E, I, H> AnyLane for Lane<E, I, H>
where
    E: Send + Sync + 'static,
    I: EventInbox<E> + Send + Sync + 'static,
    H: EventHandler<E> + Send + Sync + 'static,
{
    fn serve(self: Box<Self>, waker: DeliveryWaker) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        Box::pin(Lane::serve(*self, waker))
    }
}

/// The subscribers of the delivery, each with its own pace.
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
            event: PhantomData,
        }));
        self
    }

    /// Runs a pass of every subscriber now, then, forever, the pass of each
    /// one whenever its wait is over, and of all of them whenever `waker` is
    /// woken. Each one has a task of its own, so one's backlog, failures or
    /// slowness never delay the others. Dropping this future ends them all.
    pub async fn run(self, waker: DeliveryWaker) {
        let mut tasks = JoinSet::new();
        for lane in self.lanes {
            // Its logs go where the ones of whoever runs the delivery go.
            tasks.spawn(lane.serve(waker.clone()).with_current_subscriber());
        }
        // Not one ends by itself: a pass catches its own panics.
        while let Some(ended) = tasks.join_next().await {
            if let Err(error) = ended {
                tracing::error!(error.message = %error, "a subscriber stopped");
            }
        }
    }
}

/// Delivers the stored events of the modules to the
/// subscribers shared by the server and desktop (D25, D29, D37, D42, D46,
/// D56, D72), with [`DeliveryLanes`]: a pass of each subscriber now, then
/// whenever `waker` is woken or its wait has passed, whichever comes first.
/// A pass that delivered a whole batch is followed by another at once, one
/// that delivered less waits [`DELIVERY_INTERVAL`], and one that could not
/// read the storage waits as [`DELIVERY_BACKOFF`] says (D66).
///
/// A failure, or a panic, is logged and never stops the delivery: the event
/// stays pending and a later pass tries again. Aborting the task ends the
/// delivery to every subscriber.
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
    // The open issues of a released version (E7-1, D84).
    let released_versions = ReportingHandler::new(VersionReleasedReaction::new(
        storage.issues(),
        WorkflowDoneStatuses::new(storage.workflows()),
        waker.clone(),
        UuidV7Generator::new(SystemClock),
    ));
    // The bell (E9-1, D72). It asks holding nothing, so the main pool does.
    let notifications = ReportingHandler::new(IssueNotificationsReaction::new(
        storage.notifications(),
        notifications_core(storage, waker.clone()),
        SystemClock,
        UuidV7Generator::new(SystemClock),
    ));
    let lanes = DeliveryLanes::new()
        .with::<IdentityEvent, _, _>(storage.event_inbox(), standing)
        .with::<ProjectEvent, _, _>(storage.event_inbox(), workflow)
        .with::<WorkflowEvent, _, _>(storage.event_inbox(), removal)
        .with::<ProjectEvent, _, _>(storage.event_inbox(), writers)
        .with::<SprintEvent, _, _>(storage.event_inbox(), closed_sprints)
        .with::<VersionEvent, _, _>(storage.event_inbox(), released_versions)
        .with::<IssueEvent, _, _>(storage.event_inbox(), notifications);
    tokio::spawn(lanes.run(waker))
}
