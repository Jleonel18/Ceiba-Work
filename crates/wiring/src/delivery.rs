//! The delivery of stored events to their subscribers (D29): a task that
//! reads what each subscriber has not handled from the log and hands it to
//! them.

use std::time::Duration;

use ceiba_identity::domain::IdentityEvent;
use ceiba_integration::{
    IdentityOrganizationAccess, IssuesStatusRetirement, OrganizationStandingReaction,
    ProjectTemplateReaction, ProjectWritersReaction, ProjectsIssueAccess, SprintClosedReaction,
    StatusRemovalReaction, WorkflowDoneStatuses,
};
use ceiba_kernel::{
    DeliverPendingEvents, DeliveryError, EventHandler, EventInbox, HandlerError, Id, Subscription,
    SystemClock, UuidV7Generator,
};
use ceiba_planning::domain::SprintEvent;
use ceiba_projects::domain::ProjectEvent;
use ceiba_workflow::domain::WorkflowEvent;
use tokio::task::JoinHandle;

use crate::engine::Engine;
use crate::ports::DeliveryWaker;

/// The longest delivery waits for a wake-up before looking at the log
/// again: what bounds the delay of an event stored by another process, or
/// one whose handler failed (D29).
pub const DELIVERY_INTERVAL: Duration = Duration::from_secs(1);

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

/// One pass. Whether the next one should run at once: only when this one
/// delivered a whole batch, so there may be more. A pass that failed, or
/// delivered less, waits, so events that keep failing never make it spin.
async fn pass<E, I, H>(inbox: &I, handler: &H) -> bool
where
    E: Send + Sync,
    I: EventInbox<E> + Sync,
    H: EventHandler<E> + Sync,
{
    let batch = ceiba_kernel::DEFAULT_DELIVERY_BATCH;
    let delivered = DeliverPendingEvents::new(inbox, handler, &SystemClock, batch)
        .execute::<E>()
        .await;
    match delivered {
        Ok(report) => report.delivered == batch,
        Err(DeliveryError { message }) => {
            tracing::error!(error.message = %message, "delivering events failed");
            false
        }
    }
}

/// Delivers the stored events of identity, projects and workflow to the
/// subscribers shared by the server and desktop (D25, D29, D37, D42, D46,
/// D56), starting with a pass now, then whenever `waker` is woken or
/// [`DELIVERY_INTERVAL`] has passed, whichever comes first. A pass that
/// delivered a whole batch is followed by another at once.
///
/// A failure is logged and never stops the task: the event stays pending
/// and the next pass tries again.
pub fn spawn_event_delivery<E: Engine>(storage: &E, waker: DeliveryWaker) -> JoinHandle<()> {
    let inbox = storage.event_inbox();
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
    tokio::spawn(async move {
        loop {
            // All run every time: one subscriber's backlog never delays
            // the others.
            let more_standing = pass::<IdentityEvent, _, _>(&inbox, &standing).await;
            let more_workflow = pass::<ProjectEvent, _, _>(&inbox, &workflow).await;
            let more_removal = pass::<WorkflowEvent, _, _>(&inbox, &removal).await;
            let more_writers = pass::<ProjectEvent, _, _>(&inbox, &writers).await;
            let more_closed = pass::<SprintEvent, _, _>(&inbox, &closed_sprints).await;
            if more_standing || more_workflow || more_removal || more_writers || more_closed {
                continue;
            }
            tokio::select! {
                () = waker.notified() => {}
                () = tokio::time::sleep(DELIVERY_INTERVAL) => {}
            }
        }
    })
}
