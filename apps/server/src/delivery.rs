//! The delivery of stored events to their subscribers (D29): a task that
//! reads what each subscriber has not handled from the log and hands it to
//! them.

use std::time::Duration;

use ceiba_identity::domain::IdentityEvent;
use ceiba_kernel::{
    DeliverPendingEvents, DeliveryError, EventHandler, EventInbox, HandlerError, Subscription,
    SystemClock, UuidV7Generator,
};
use ceiba_storage_sql::postgres::PostgresStorage;
use tokio::task::JoinHandle;

use crate::ports::DeliveryWaker;
use crate::report_internal_error;
use ceiba_integration::{IdentityOrganizationAccess, OrganizationStandingReaction};

/// The longest delivery waits for a wake-up before looking at the log
/// again: what bounds the delay of an event stored by another process, or
/// one whose handler failed (D29).
pub const DELIVERY_INTERVAL: Duration = Duration::from_secs(1);

/// Reports every failure of the handler it wraps before returning it: the
/// kernel's pass only counts the failures.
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
    E: Sync,
    H: EventHandler<E> + Sync,
{
    fn subscription(&self) -> Subscription {
        self.inner.subscription()
    }

    async fn handle(&self, event: &E) -> Result<(), HandlerError> {
        let result = self.inner.handle(event).await;
        if let Err(error) = &result {
            report_internal_error(&format!(
                "subscriber {} failed: {}",
                self.inner.subscription().name,
                error.message
            ));
        }
        result
    }
}

/// One pass. Whether the next one should run at once: only when this one
/// delivered a whole batch, so there may be more. A pass that failed, or
/// delivered less, waits, so events that keep failing never make it spin.
async fn pass<I, H>(inbox: &I, handler: &H) -> bool
where
    I: EventInbox<IdentityEvent> + Sync,
    H: EventHandler<IdentityEvent> + Sync,
{
    let batch = ceiba_kernel::DEFAULT_DELIVERY_BATCH;
    let delivered = DeliverPendingEvents::new(inbox, handler, &SystemClock, batch)
        .execute::<IdentityEvent>()
        .await;
    match delivered {
        Ok(report) => report.delivered == batch,
        Err(DeliveryError { message }) => {
            report_internal_error(&format!("delivering events failed: {message}"));
            false
        }
    }
}

/// Delivers the stored events of identity to the subscribers of this
/// server, starting with a pass now (which also delivers what was stored
/// before this server started), then whenever `waker` is woken or
/// [`DELIVERY_INTERVAL`] has passed, whichever comes first. A pass that
/// delivered a whole batch is followed by another at once.
///
/// A failure is reported and never stops the task: the event stays pending
/// and the next pass tries again.
pub fn spawn_event_delivery(storage: &PostgresStorage, waker: DeliveryWaker) -> JoinHandle<()> {
    let inbox = storage.event_inbox();
    let access = IdentityOrganizationAccess::new(storage.accounts(), storage.organizations());
    let standing = ReportingHandler::new(OrganizationStandingReaction::new(
        storage.projects(),
        access,
        waker.clone(),
        SystemClock,
        UuidV7Generator::new(SystemClock),
    ));
    tokio::spawn(async move {
        loop {
            if pass(&inbox, &standing).await {
                continue;
            }
            tokio::select! {
                () = waker.notified() => {}
                () = tokio::time::sleep(DELIVERY_INTERVAL) => {}
            }
        }
    })
}
