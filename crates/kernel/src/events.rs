//! The event bus (D29): durable delivery of stored domain events to the
//! subscribers that react to them.
//!
//! Generic over the event type: the kernel knows nothing about accounts or
//! projects. Every event is already stored in the change log, in the same
//! transaction as its change (D12, D18); an [`EventInbox`] reads from that
//! log what a subscriber has not acknowledged yet, and
//! [`DeliverPendingEvents`] hands it to the subscriber's [`EventHandler`].
//!
//! Delivery is at least once: a handler that fails leaves its event pending,
//! to be tried again after a wait that grows with every failure
//! ([`RetryPolicy`]), and a crash between handling and acknowledging
//! delivers it again. Every handler must therefore be idempotent.

use std::future::Future;
use std::time::Duration;

use crate::{Clock, Id, Timestamp};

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
    /// How many times the handler of this subscriber has failed on it so
    /// far: 0 if never.
    pub attempts: u32,
}

/// How long a failed event waits before its next attempt: `first` after the
/// first failure, the double after each following one, never more than
/// `max` (D29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    pub first: Duration,
    pub max: Duration,
}

impl RetryPolicy {
    /// 1 second after the first failure, up to 15 minutes.
    pub const STANDARD: Self = Self {
        first: Duration::from_secs(1),
        max: Duration::from_secs(15 * 60),
    };

    /// When to try again an event that failed at `failed_at` for the
    /// `attempts`-th time (the first failure is 1).
    pub fn retry_at(&self, failed_at: Timestamp, attempts: u32) -> Timestamp {
        failed_at.saturating_add(self.wait(attempts))
    }

    /// How long to wait after the `attempts`-th failure in a row (the first
    /// failure is 1).
    pub fn wait(&self, attempts: u32) -> Duration {
        // 2^(attempts - 1), saturating: past 2^31 the wait is `max` anyway.
        let doublings = attempts.saturating_sub(1);
        let factor = 1_u32.checked_shl(doublings).unwrap_or(u32::MAX);
        self.first.saturating_mul(factor).min(self.max)
    }
}

/// Failure of the storage behind an [`EventInbox`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryError {
    pub message: String,
}

/// Failure of a reaction. The event stays pending and is delivered again
/// once its wait is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerError {
    pub message: String,
}

/// The stored events, seen by one subscriber at a time.
pub trait EventInbox<E> {
    /// Up to `limit` stored events whose kind is one of
    /// `subscription.kinds` and that `subscription.name` has not
    /// acknowledged and is not waiting to be tried again at `now`
    /// (see [`Self::record_failure`]), in order of the instant since which
    /// they are ready, then by identifier: an event that never failed is
    /// ready since it occurred, one that failed since its `retry_at`. So an
    /// event whose wait has just ended goes behind those that were already
    /// waiting, and slow failing events cannot starve later ones. Events
    /// stored before the subscriber existed are pending too.
    fn pending(
        &self,
        subscription: Subscription,
        limit: usize,
        now: Timestamp,
    ) -> impl Future<Output = Result<Vec<PendingEvent<E>>, DeliveryError>> + Send;

    /// Records that `subscriber` handled the event `event` at `at`, so it is
    /// no longer pending for it, and forgets its failures, all in one
    /// atomic step. Acknowledging an event already acknowledged
    /// changes nothing and is not an error: two processes may deliver the
    /// same event at the same time.
    fn acknowledge(
        &self,
        subscriber: &'static str,
        event: Id,
        at: Timestamp,
    ) -> impl Future<Output = Result<(), DeliveryError>> + Send;

    /// Records that the handler of `subscriber` has failed `attempts` times
    /// on `event` and that it is not to be tried again before `retry_at`.
    /// Replaces any earlier record.
    fn record_failure(
        &self,
        subscriber: &'static str,
        event: Id,
        attempts: u32,
        retry_at: Timestamp,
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

/// How many events one pass of [`DeliverPendingEvents`] delivers at most,
/// unless told otherwise (D29).
pub const DEFAULT_DELIVERY_BATCH: usize = 100;

/// One pass of delivery to one subscriber: reads up to `batch` pending
/// events, hands each to the handler in order and acknowledges those it
/// handled. A failing event does not stop the others: it waits as the
/// [`RetryPolicy`] says and does not count as pending until then. The clock
/// is read once to choose the batch, and again when each handler returns:
/// that instant stamps the delivery, or starts the wait after a failure.
pub struct DeliverPendingEvents<'a, I, H, C> {
    inbox: &'a I,
    handler: &'a H,
    clock: &'a C,
    batch: usize,
    policy: RetryPolicy,
}

impl<'a, I, H, C> DeliverPendingEvents<'a, I, H, C> {
    pub fn new(inbox: &'a I, handler: &'a H, clock: &'a C, batch: usize) -> Self {
        Self {
            inbox,
            handler,
            clock,
            batch,
            policy: RetryPolicy::STANDARD,
        }
    }

    /// Waits as `policy` says after a failure, instead of
    /// [`RetryPolicy::STANDARD`].
    #[must_use]
    pub fn with_retry_policy(mut self, policy: RetryPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Runs the pass. Fails only when the inbox fails; a failing handler is
    /// counted in [`DeliveryReport::failed`].
    pub async fn execute<E>(&self) -> Result<DeliveryReport, DeliveryError>
    where
        I: EventInbox<E>,
        H: EventHandler<E>,
        C: Clock,
    {
        let subscription = self.handler.subscription();
        // One instant chooses the whole batch; the outcome of each event is
        // stamped when its handler returns, so a slow handler, or the ones
        // before it in the batch, never shorten its wait.
        let chosen_at = self.clock.now();
        let pending = self
            .inbox
            .pending(subscription, self.batch, chosen_at)
            .await?;
        let mut report = DeliveryReport::default();
        for PendingEvent {
            id,
            event,
            attempts,
        } in pending
        {
            let outcome = self.handler.handle(&event).await;
            let now = self.clock.now();
            match outcome {
                Ok(()) => {
                    // A failure to record it stops the pass: the event is
                    // delivered again, which handlers must tolerate.
                    self.inbox.acknowledge(subscription.name, id, now).await?;
                    report.delivered += 1;
                }
                Err(_) => {
                    let attempts = attempts.saturating_add(1);
                    let retry_at = self.policy.retry_at(now, attempts);
                    // A failure to record it stops the pass, like one to
                    // acknowledge: the event is tried again at once.
                    self.inbox
                        .record_failure(subscription.name, id, attempts, retry_at)
                        .await?;
                    report.failed += 1;
                }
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

    const NOW: &str = "2026-11-10T16:00:00Z";

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339(NOW).unwrap()
    }

    struct FixedClock;

    impl Clock for FixedClock {
        fn now(&self) -> Timestamp {
            now()
        }
    }

    /// Moves one second forward each time it is read: the time a handler
    /// takes.
    struct AdvancingClock {
        reads: Mutex<u64>,
    }

    impl Clock for AdvancingClock {
        fn now(&self) -> Timestamp {
            let mut reads = self.reads.lock().unwrap();
            let at = now().saturating_add(std::time::Duration::from_secs(*reads));
            *reads += 1;
            at
        }
    }

    struct FakeInbox {
        events: Vec<(Id, u32)>,
        fail_acknowledge_of: Option<Id>,
        fail_record_failure_of: Option<Id>,
        acknowledged: Mutex<Vec<(&'static str, Id, Timestamp)>>,
        failures: Mutex<Vec<(&'static str, Id, u32, Timestamp)>>,
        asked: Mutex<Vec<(&'static str, usize, Timestamp)>>,
    }

    impl FakeInbox {
        fn with(events: Vec<(Id, u32)>) -> Self {
            Self {
                events,
                fail_acknowledge_of: None,
                fail_record_failure_of: None,
                acknowledged: Mutex::default(),
                failures: Mutex::default(),
                asked: Mutex::default(),
            }
        }
    }

    impl EventInbox<u32> for FakeInbox {
        async fn pending(
            &self,
            subscription: Subscription,
            limit: usize,
            now: Timestamp,
        ) -> Result<Vec<PendingEvent<u32>>, DeliveryError> {
            self.asked
                .lock()
                .unwrap()
                .push((subscription.name, limit, now));
            let done = self.acknowledged.lock().unwrap().clone();
            let failures = self.failures.lock().unwrap().clone();
            let failure_of = |id: Id| {
                failures
                    .iter()
                    .rev()
                    .find(|(name, event, ..)| *name == subscription.name && *event == id)
            };
            Ok(self
                .events
                .iter()
                .filter(|(id, _)| {
                    !done
                        .iter()
                        .any(|(n, e, _)| (*n, *e) == (subscription.name, *id))
                })
                .filter(|(id, _)| failure_of(*id).is_none_or(|(.., retry_at)| *retry_at <= now))
                .take(limit)
                .map(|(id, event)| PendingEvent {
                    id: *id,
                    event: *event,
                    attempts: failure_of(*id).map_or(0, |(_, _, attempts, _)| *attempts),
                })
                .collect())
        }

        async fn acknowledge(
            &self,
            subscriber: &'static str,
            event: Id,
            at: Timestamp,
        ) -> Result<(), DeliveryError> {
            if self.fail_acknowledge_of == Some(event) {
                return Err(DeliveryError {
                    message: "disk full".to_owned(),
                });
            }
            self.acknowledged
                .lock()
                .unwrap()
                .push((subscriber, event, at));
            Ok(())
        }

        async fn record_failure(
            &self,
            subscriber: &'static str,
            event: Id,
            attempts: u32,
            retry_at: Timestamp,
        ) -> Result<(), DeliveryError> {
            if self.fail_record_failure_of == Some(event) {
                return Err(DeliveryError {
                    message: "disk full".to_owned(),
                });
            }
            self.failures
                .lock()
                .unwrap()
                .push((subscriber, event, attempts, retry_at));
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

            let report = DeliverPendingEvents::new(&inbox, &handler, &FixedClock, 10)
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
                vec![(name, a, now()), (name, b, now()), (name, c, now())]
            );
            // The clock is read once per pass, and the pass asks with it.
            assert_eq!(*inbox.asked.lock().unwrap(), vec![(name, 10, now())]);
        });
    }
    #[test]
    fn a_failing_event_is_counted_not_acknowledged_and_does_not_stop_the_rest() {
        block_on(async {
            let (a, b, c) = (id(1), id(2), id(3));
            let inbox = FakeInbox::with(vec![(a, 10), (b, 20), (c, 30)]);
            let handler = FakeHandler::failing_on(vec![20]);

            let report = DeliverPendingEvents::new(&inbox, &handler, &FixedClock, 10)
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
                vec![(name, a, now()), (name, c, now())]
            );
            // The failure is recorded with its wait: 1 second after the first.
            let retry_at = now().saturating_add(std::time::Duration::from_secs(1));
            assert_eq!(
                *inbox.failures.lock().unwrap(),
                vec![(name, b, 1, retry_at)]
            );
        });
    }
    #[test]
    fn a_pass_handles_at_most_one_batch() {
        block_on(async {
            let inbox = FakeInbox::with((1..=5).map(|n| (id(n), n as u32)).collect());
            let handler = FakeHandler::failing_on(vec![]);

            let report = DeliverPendingEvents::new(&inbox, &handler, &FixedClock, 2)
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

            let error = DeliverPendingEvents::new(&inbox, &handler, &FixedClock, 10)
                .execute()
                .await
                .unwrap_err();

            assert_eq!(error.message, "disk full");
            assert_eq!(*handler.handled.lock().unwrap(), vec![10, 20]);
            assert_eq!(
                *inbox.acknowledged.lock().unwrap(),
                vec![(SUBSCRIPTION.name, a, now())]
            );
        });
    }
    #[test]
    fn a_failure_to_record_a_failure_stops_the_pass() {
        block_on(async {
            let (a, b, c) = (id(1), id(2), id(3));
            let mut inbox = FakeInbox::with(vec![(a, 10), (b, 20), (c, 30)]);
            inbox.fail_record_failure_of = Some(a);
            let handler = FakeHandler::failing_on(vec![10]);

            let error = DeliverPendingEvents::new(&inbox, &handler, &FixedClock, 10)
                .execute()
                .await
                .unwrap_err();

            assert_eq!(error.message, "disk full");
            assert_eq!(*handler.handled.lock().unwrap(), vec![10]);
        });
    }
    #[test]
    fn a_failing_event_waits_and_comes_back_with_its_failures_counted() {
        block_on(async {
            let (a, b) = (id(1), id(2));
            let inbox = FakeInbox::with(vec![(a, 10), (b, 20)]);
            let handler = FakeHandler::failing_on(vec![10]);
            let pass = || DeliverPendingEvents::new(&inbox, &handler, &FixedClock, 1);

            // Alone in the batch, `a` fails and waits; the next pass moves on.
            let first = pass().execute().await.unwrap();
            assert_eq!((first.delivered, first.failed), (0, 1));
            let second = pass().execute().await.unwrap();
            assert_eq!((second.delivered, second.failed), (1, 0));
            assert_eq!(*handler.handled.lock().unwrap(), vec![10, 20]);

            // Later (the fake clock stands still, so move the record back)
            // the event is due again and arrives with one failure counted.
            inbox.failures.lock().unwrap()[0].3 = now();
            let third = pass().execute().await.unwrap();
            assert_eq!((third.delivered, third.failed), (0, 1));
            let failures = inbox.failures.lock().unwrap().clone();
            let retry_at = now().saturating_add(std::time::Duration::from_secs(2));
            assert_eq!(failures.last(), Some(&(SUBSCRIPTION.name, a, 2, retry_at)));
        });
    }
    #[test]
    fn the_wait_and_the_delivery_count_from_when_the_handler_returns() {
        block_on(async {
            let (a, b) = (id(1), id(2));
            let inbox = FakeInbox::with(vec![(a, 10), (b, 20)]);
            let handler = FakeHandler::failing_on(vec![20]);
            let clock = AdvancingClock {
                reads: Mutex::new(0),
            };

            DeliverPendingEvents::new(&inbox, &handler, &clock, 10)
                .execute()
                .await
                .unwrap();

            // Chosen at +0 s; `a` returns at +1 s, `b` fails at +2 s and
            // waits one second from then, not from the start of the pass.
            let at = |seconds| now().saturating_add(std::time::Duration::from_secs(seconds));
            assert_eq!(inbox.asked.lock().unwrap()[0].2, at(0));
            assert_eq!(
                *inbox.acknowledged.lock().unwrap(),
                vec![(SUBSCRIPTION.name, a, at(1))]
            );
            assert_eq!(
                *inbox.failures.lock().unwrap(),
                vec![(SUBSCRIPTION.name, b, 1, at(3))]
            );
        });
    }

    #[test]
    fn a_custom_retry_policy_sets_the_wait() {
        block_on(async {
            let a = id(1);
            let inbox = FakeInbox::with(vec![(a, 10)]);
            let handler = FakeHandler::failing_on(vec![10]);
            let policy = RetryPolicy {
                first: std::time::Duration::from_secs(5),
                max: std::time::Duration::from_secs(7),
            };

            DeliverPendingEvents::new(&inbox, &handler, &FixedClock, 10)
                .with_retry_policy(policy)
                .execute()
                .await
                .unwrap();

            let retry_at = now().saturating_add(std::time::Duration::from_secs(5));
            assert_eq!(
                *inbox.failures.lock().unwrap(),
                vec![(SUBSCRIPTION.name, a, 1, retry_at)]
            );
        });
    }
    #[test]
    fn the_wait_doubles_up_to_the_maximum_and_never_overflows() {
        let policy = RetryPolicy::STANDARD;
        let failed_at = now();
        let wait = |attempts| {
            let retry_at = policy.retry_at(failed_at, attempts);
            (retry_at.as_unix_millis() - failed_at.as_unix_millis()) / 1000
        };
        assert_eq!(wait(1), 1);
        assert_eq!(wait(2), 2);
        assert_eq!(wait(3), 4);
        assert_eq!(wait(10), 512);
        assert_eq!(wait(11), 900);
        assert_eq!(wait(30), 900);
        assert_eq!(wait(0), 1);
        assert_eq!(wait(u32::MAX), 900);
        // Past the last instant a Timestamp holds, it stops there.
        let last = Timestamp::UNIX_EPOCH.saturating_add(std::time::Duration::MAX);
        assert_eq!(policy.retry_at(last, u32::MAX), last);
    }
}
