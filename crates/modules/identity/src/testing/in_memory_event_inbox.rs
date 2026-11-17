use std::sync::{Arc, Mutex};

use ceiba_kernel::{DeliveryError, EventInbox, Id, PendingEvent, Subscription, Timestamp};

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
        now: Timestamp,
    ) -> Result<Vec<PendingEvent<IdentityEvent>>, DeliveryError> {
        yield_now().await;
        let state = self.state.lock().unwrap();
        let mut events: Vec<&IdentityEvent> = state
            .events
            .iter()
            .filter(|event| subscription.kinds.contains(&event.name()))
            .filter(|event| !state.delivered.contains(&(subscription.name, event.id())))
            .filter(|event| {
                state
                    .failures
                    .get(&(subscription.name, event.id()))
                    .is_none_or(|(_, retry_at)| *retry_at <= now)
            })
            .collect();
        // By the instant since which the event is ready: its retry if it
        // failed, when it occurred otherwise.
        events.sort_by_key(|event| {
            let ready_since = state
                .failures
                .get(&(subscription.name, event.id()))
                .map_or_else(|| event.occurred_at(), |(_, retry_at)| *retry_at);
            (ready_since, event.id())
        });
        Ok(events
            .into_iter()
            .take(limit)
            .map(|event| PendingEvent {
                id: event.id(),
                event: event.clone(),
                attempts: state
                    .failures
                    .get(&(subscription.name, event.id()))
                    .map_or(0, |(attempts, _)| *attempts),
            })
            .collect())
    }

    async fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
        _at: Timestamp,
    ) -> Result<(), DeliveryError> {
        yield_now().await;
        // One lock: the delivery and the end of the wait change together.
        let mut state = self.state.lock().unwrap();
        state.delivered.insert((subscriber, event));
        state.failures.remove(&(subscriber, event));
        Ok(())
    }

    async fn record_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        yield_now().await;
        self.state
            .lock()
            .unwrap()
            .failures
            .insert((subscriber, event), (attempts, retry_at));
        Ok(())
    }
}

impl InMemoryIdentityEventInbox {
    /// Test-only: the failure stored for the event, as (attempts, retry_at).
    pub fn failure_of(&self, subscriber: &'static str, event: Id) -> Option<(u32, Timestamp)> {
        self.state
            .lock()
            .unwrap()
            .failures
            .get(&(subscriber, event))
            .copied()
    }
}
