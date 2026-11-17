use std::sync::{Arc, Mutex};

use ceiba_kernel::{DeliveryError, EventInbox, Id, PendingEvent, Subscription};

use super::in_memory::{State, yield_now};
use crate::domain::IdentityEvent;

/// The stored events of the identity module, seen by one subscriber at a
/// time (D29), in memory. It reads the same storage as the
/// [`InMemoryAccountRepository`](super::InMemoryAccountRepository) it comes
/// from, acknowledgements included: get it with its `event_inbox()`.
#[derive(Debug, Clone)]
pub struct InMemoryIdentityEventInbox {
    state: Arc<Mutex<State>>,
}

impl InMemoryIdentityEventInbox {
    pub(super) fn new(state: Arc<Mutex<State>>) -> Self {
        Self { state }
    }
}

impl EventInbox<IdentityEvent> for InMemoryIdentityEventInbox {
    async fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
    ) -> Result<Vec<PendingEvent<IdentityEvent>>, DeliveryError> {
        yield_now().await;
        let state = self.state.lock().unwrap();
        let mut events: Vec<&IdentityEvent> = state
            .events
            .iter()
            .filter(|event| subscription.kinds.contains(&event.name()))
            .filter(|event| !state.delivered.contains(&(subscription.name, event.id())))
            .collect();
        events.sort_by_key(|event| (event.occurred_at(), event.id()));
        Ok(events
            .into_iter()
            .take(limit)
            .map(|event| PendingEvent {
                id: event.id(),
                event: event.clone(),
            })
            .collect())
    }

    async fn acknowledge(&self, subscriber: &'static str, event: Id) -> Result<(), DeliveryError> {
        yield_now().await;
        self.state
            .lock()
            .unwrap()
            .delivered
            .insert((subscriber, event));
        Ok(())
    }
}
