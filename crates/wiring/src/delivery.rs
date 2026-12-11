//! The delivery of stored events to their subscribers (D29): a task that
//! reads what each subscriber has not handled from the log and hands it to
//! them.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use ceiba_http::InternalErrorHook;
use ceiba_identity::domain::IdentityEvent;
use ceiba_integration::{
    IdentityOrganizationAccess, IssuesStatusRetirement, OrganizationStandingReaction,
    ProjectTemplateReaction, ProjectWritersReaction, ProjectsIssueAccess, SprintClosedReaction,
    StatusRemovalReaction, WorkflowDoneStatuses,
};
use ceiba_kernel::{
    DeliverPendingEvents, DeliveryError, EventHandler, EventInbox, HandlerError, Subscription,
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

/// Reports every failure of the handler it wraps before returning it: the
/// kernel's pass only counts the failures.
pub struct ReportingHandler<H> {
    inner: H,
    on_error: InternalErrorHook,
}

impl<H> ReportingHandler<H> {
    pub fn new(inner: H, on_error: InternalErrorHook) -> Self {
        Self { inner, on_error }
    }
}

// By hand: the hook is a closure, which has no `Debug`.
impl<H: fmt::Debug> fmt::Debug for ReportingHandler<H> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReportingHandler")
            .field("inner", &self.inner)
            .finish_non_exhaustive()
    }
}

impl<E, H> EventHandler<E> for ReportingHandler<H>
where
    E: Sync,
    H: EventHandler<E> + Sync,
{
    fn subscription(&self) -> Subscription {
        self.inner.subscription()
    }

    async fn handle(&self, event: &E) -> Result<(), HandlerError> {
        let result = self.inner.handle(event).await;
        if let Err(error) = &result {
            let detail = format!(
                "subscriber {} failed: {}",
                self.inner.subscription().name,
                error.message
            );
            (self.on_error)(&detail);
        }
        result
    }
}

/// One pass. Whether the next one should run at once: only when this one
/// delivered a whole batch, so there may be more. A pass that failed, or
/// delivered less, waits, so events that keep failing never make it spin.
async fn pass<E, I, H>(inbox: &I, handler: &H, on_error: &InternalErrorHook) -> bool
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
            let detail = format!("delivering events failed: {message}");
            on_error(&detail);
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
/// A failure is reported through `on_error` and never stops the task: the
/// event stays pending and the next pass tries again.
pub fn spawn_event_delivery<E: Engine>(
    storage: &E,
    waker: DeliveryWaker,
    on_error: InternalErrorHook,
) -> JoinHandle<()> {
    let inbox = storage.event_inbox();
    let access = IdentityOrganizationAccess::new(storage.accounts(), storage.organizations());
    let standing = ReportingHandler::new(
        OrganizationStandingReaction::new(
            storage.projects(),
            access,
            waker.clone(),
            SystemClock,
            UuidV7Generator::new(SystemClock),
        ),
        Arc::clone(&on_error),
    );
    let workflow = ReportingHandler::new(
        ProjectTemplateReaction::new(
            storage.workflows(),
            waker.clone(),
            SystemClock,
            UuidV7Generator::new(SystemClock),
        ),
        Arc::clone(&on_error),
    );
    let removal = ReportingHandler::new(
        StatusRemovalReaction::new(
            storage.workflows(),
            IssuesStatusRetirement::new(storage.issues()),
            waker.clone(),
            SystemClock,
            UuidV7Generator::new(SystemClock),
        ),
        Arc::clone(&on_error),
    );
    // The question goes through its reserved pool: the refresh asks while
    // it holds the project's copy, and saves waiting for that copy may hold
    // every connection of the main pool (D46).
    let asking = storage.for_writer_questions();
    let writers = ReportingHandler::new(
        ProjectWritersReaction::new(
            storage.issues(),
            ProjectsIssueAccess::new(
                asking.projects(),
                IdentityOrganizationAccess::new(asking.accounts(), asking.organizations()),
            ),
        ),
        Arc::clone(&on_error),
    );
    // The unfinished issues of a closed sprint (E6-3, D56).
    let closed_sprints = ReportingHandler::new(
        SprintClosedReaction::new(
            storage.issues(),
            WorkflowDoneStatuses::new(storage.workflows()),
            waker.clone(),
            UuidV7Generator::new(SystemClock),
        ),
        Arc::clone(&on_error),
    );
    tokio::spawn(async move {
        loop {
            // All run every time: one subscriber's backlog never delays
            // the others.
            let more_standing = pass::<IdentityEvent, _, _>(&inbox, &standing, &on_error).await;
            let more_workflow = pass::<ProjectEvent, _, _>(&inbox, &workflow, &on_error).await;
            let more_removal = pass::<WorkflowEvent, _, _>(&inbox, &removal, &on_error).await;
            let more_writers = pass::<ProjectEvent, _, _>(&inbox, &writers, &on_error).await;
            let more_closed = pass::<SprintEvent, _, _>(&inbox, &closed_sprints, &on_error).await;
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
