//! The event bus (D29): durable delivery of stored domain events to the
//! subscribers that react to them.
//!
//! Generic over the event type: the kernel knows nothing about accounts or
//! projects. Every event is already stored in the change log, in the same
//! transaction as its change (D12, D18); an [`EventInbox`] reads from that
//! log what a subscriber has not acknowledged yet, and
//! [`DeliverPendingEvents`] hands it to the subscriber's [`EventHandler`].
//!
//! Delivery is at least once: a handler that fails leaves its event pending
//! for the next pass, and a crash between handling and acknowledging
//! delivers it again. Every handler must therefore be idempotent.

use std::future::Future;

use crate::Id;

/// Who receives events and which ones: a stable name, stored with every
/// acknowledgement, and the kinds of event it reacts to (the names the
/// change log stores them under).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subscription {
    pub name: &'static str,
    pub kinds: &'static [&'static str],
}

/// A stored event not yet acknowledged by a subscriber.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingEvent<E> {
    /// The identifier of the event in the change log.
    pub id: Id,
    pub event: E,
}

/// Failure of the storage behind an [`EventInbox`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryError {
    pub message: String,
}

/// Failure of a reaction. The event stays pending and is delivered again in
/// the next pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerError {
    pub message: String,
}

/// The stored events, seen by one subscriber at a time.
pub trait EventInbox<E> {
    /// Up to `limit` stored events whose kind is one of
    /// `subscription.kinds` and that `subscription.name` has not
    /// acknowledged, oldest first (by the instant they occurred, then by
    /// identifier). Events stored before the subscriber existed are
    /// pending too.
    fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<PendingEvent<E>>, DeliveryError>> + Send;

    /// Records that `subscriber` handled the event `event`, so it is no
    /// longer pending for it. Acknowledging an event already acknowledged
    /// changes nothing and is not an error: two processes may deliver the
    /// same event at the same time.
    fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
    ) -> impl Future<Output = Result<(), DeliveryError>> + Send;
}

/// A reaction to stored events.
pub trait EventHandler<E> {
    /// Who this handler is and which events it wants.
    fn subscription(&self) -> Subscription;

    /// Reacts to one event. Must be idempotent: the same event may arrive
    /// more than once.
    fn handle(&self, event: &E) -> impl Future<Output = Result<(), HandlerError>> + Send;
}

/// What one pass of delivery did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeliveryReport {
    /// Events handled and acknowledged.
    pub delivered: usize,
    /// Events whose handler failed; they stay pending.
    pub failed: usize,
}

/// One pass of delivery to one subscriber: reads up to `batch` pending
/// events, hands each to the handler in order and acknowledges those it
/// handled. A failing event does not stop the others.
pub struct DeliverPendingEvents<'a, I, H> {
    inbox: &'a I,
    handler: &'a H,
    batch: usize,
}

impl<'a, I, H> DeliverPendingEvents<'a, I, H> {
    /// How many events one pass delivers at most, unless told otherwise.
    pub const DEFAULT_BATCH: usize = 100;

    pub fn new(inbox: &'a I, handler: &'a H, batch: usize) -> Self {
        Self {
            inbox,
            handler,
            batch,
        }
    }

    /// Runs the pass. Fails only when the inbox fails; a failing handler is
    /// counted in [`DeliveryReport::failed`].
    pub async fn execute<E>(&self) -> Result<DeliveryReport, DeliveryError>
    where
        I: EventInbox<E>,
        H: EventHandler<E>,
    {
        let subscription = self.handler.subscription();
        let pending = self.inbox.pending(subscription, self.batch).await?;
        let mut report = DeliveryReport::default();
        for PendingEvent { id, event } in pending {
            match self.handler.handle(&event).await {
                Ok(()) => {
                    // A failure to record it stops the pass: the event is
                    // delivered again, which handlers must tolerate.
                    self.inbox.acknowledge(subscription.name, id).await?;
                    report.delivered += 1;
                }
                Err(_) => report.failed += 1,
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::sync::Mutex;

    use futures::executor::block_on;

    use super::*;
    use crate::Timestamp;

    const SUBSCRIPTION: Subscription = Subscription {
        name: "test.subscriber",
        kinds: &["Thing"],
    };

    fn id(n: u64) -> Id {
        Id::new_v7(
            Timestamp::parse_rfc3339("2026-11-10T15:00:00Z")
                .unwrap()
                .saturating_add(std::time::Duration::from_secs(n)),
        )
    }

    struct FakeInbox {
        events: Vec<(Id, u32)>,
        fail_acknowledge_of: Option<Id>,
        acknowledged: Mutex<Vec<(&'static str, Id)>>,
        asked: Mutex<Vec<(&'static str, usize)>>,
    }

    impl FakeInbox {
        fn with(events: Vec<(Id, u32)>) -> Self {
            Self {
                events,
                fail_acknowledge_of: None,
                acknowledged: Mutex::default(),
                asked: Mutex::default(),
            }
        }
    }

    impl EventInbox<u32> for FakeInbox {
        async fn pending(
            &self,
            subscription: Subscription,
            limit: usize,
        ) -> Result<Vec<PendingEvent<u32>>, DeliveryError> {
            self.asked.lock().unwrap().push((subscription.name, limit));
            let done = self.acknowledged.lock().unwrap().clone();
            Ok(self
                .events
                .iter()
                .filter(|(id, _)| !done.contains(&(subscription.name, *id)))
                .take(limit)
                .map(|(id, event)| PendingEvent {
                    id: *id,
                    event: *event,
                })
                .collect())
        }

        async fn acknowledge(
            &self,
            subscriber: &'static str,
            event: Id,
        ) -> Result<(), DeliveryError> {
            if self.fail_acknowledge_of == Some(event) {
                return Err(DeliveryError {
                    message: "disk full".to_owned(),
                });
            }
            self.acknowledged.lock().unwrap().push((subscriber, event));
            Ok(())
        }
    }

    struct FakeHandler {
        failing: Vec<u32>,
        handled: Mutex<Vec<u32>>,
    }

    impl FakeHandler {
        fn failing_on(failing: Vec<u32>) -> Self {
            Self {
                failing,
                handled: Mutex::default(),
            }
        }
    }

    impl EventHandler<u32> for FakeHandler {
        fn subscription(&self) -> Subscription {
            SUBSCRIPTION
        }

        async fn handle(&self, event: &u32) -> Result<(), HandlerError> {
            self.handled.lock().unwrap().push(*event);
            if self.failing.contains(event) {
                return Err(HandlerError {
                    message: "no".to_owned(),
                });
            }
            Ok(())
        }
    }

    #[test]
    fn events_are_handled_in_order_and_acknowledged() {
        block_on(async {
            let (a, b, c) = (id(1), id(2), id(3));
            let inbox = FakeInbox::with(vec![(a, 10), (b, 20), (c, 30)]);
            let handler = FakeHandler::failing_on(vec![]);

            let report = DeliverPendingEvents::new(&inbox, &handler, 10)
                .execute()
                .await
                .unwrap();

            assert_eq!(
                report,
                DeliveryReport {
                    delivered: 3,
                    failed: 0
                }
            );
            assert_eq!(*handler.handled.lock().unwrap(), vec![10, 20, 30]);
            let name = SUBSCRIPTION.name;
            assert_eq!(
                *inbox.acknowledged.lock().unwrap(),
                vec![(name, a), (name, b), (name, c)]
            );
            assert_eq!(*inbox.asked.lock().unwrap(), vec![(name, 10)]);
        });
    }
    #[test]
    fn a_failing_event_is_counted_not_acknowledged_and_does_not_stop_the_rest() {
        block_on(async {
            let (a, b, c) = (id(1), id(2), id(3));
            let inbox = FakeInbox::with(vec![(a, 10), (b, 20), (c, 30)]);
            let handler = FakeHandler::failing_on(vec![20]);

            let report = DeliverPendingEvents::new(&inbox, &handler, 10)
                .execute()
                .await
                .unwrap();

            assert_eq!(
                report,
                DeliveryReport {
                    delivered: 2,
                    failed: 1
                }
            );
            assert_eq!(*handler.handled.lock().unwrap(), vec![10, 20, 30]);
            let name = SUBSCRIPTION.name;
            assert_eq!(
                *inbox.acknowledged.lock().unwrap(),
                vec![(name, a), (name, c)]
            );
        });
    }
    #[test]
    fn a_pass_handles_at_most_one_batch() {
        block_on(async {
            let inbox = FakeInbox::with((1..=5).map(|n| (id(n), n as u32)).collect());
            let handler = FakeHandler::failing_on(vec![]);

            let report = DeliverPendingEvents::new(&inbox, &handler, 2)
                .execute()
                .await
                .unwrap();

            assert_eq!(report.delivered, 2);
            assert_eq!(*handler.handled.lock().unwrap(), vec![1, 2]);
        });
    }
    #[test]
    fn a_failure_to_acknowledge_stops_the_pass() {
        block_on(async {
            let (a, b, c) = (id(1), id(2), id(3));
            let mut inbox = FakeInbox::with(vec![(a, 10), (b, 20), (c, 30)]);
            inbox.fail_acknowledge_of = Some(b);
            let handler = FakeHandler::failing_on(vec![]);

            let error = DeliverPendingEvents::new(&inbox, &handler, 10)
                .execute()
                .await
                .unwrap_err();

            assert_eq!(error.message, "disk full");
            assert_eq!(*handler.handled.lock().unwrap(), vec![10, 20]);
            assert_eq!(
                *inbox.acknowledged.lock().unwrap(),
                vec![(SUBSCRIPTION.name, a)]
            );
        });
    }
}
