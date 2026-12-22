//! Steps of the wait of event delivery after its storage fails (E13-3,
//! D29, D66). Each scenario runs the delivery loop on a runtime of its own
//! whose clock is paused, so a minute of waits passes in an instant and the
//! seconds the steps name are exact.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ceiba_kernel::{
    DeliveryError, EventHandler, EventInbox, HandlerError, Id, PendingEvent, Subscription,
    Timestamp,
};
use ceiba_wiring::{
    DeliveryLanes, DeliveryWaker, LogFilter, LogFormat, ReportingHandler, StoredEvent,
    log_subscriber,
};
use cucumber::{given, then, when};
use tokio::time::Instant;
use tracing::instrument::WithSubscriber;

use super::{SharedBuffer, WiringWorld};

/// The subscriber the steps call «el suscriptor».
const FIRST: &str = "prueba.primero";
/// The other one of a scenario with two.
const OTHER: &str = "prueba.otro";

#[derive(Debug, Clone, Copy)]
struct TestEvent(Id);

impl StoredEvent for TestEvent {
    fn event_id(&self) -> Id {
        self.0
    }
}

/// What a handler does with its events.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Behaviour {
    #[default]
    Works,
    /// Its first event never ends.
    Hangs,
    /// Panics with this event, every time.
    PanicsWith(Id),
}

/// Everything that happened, in seconds since delivery started.
#[derive(Debug, Default)]
struct Record {
    /// When each subscriber read its inbox, failed or not.
    reads: Vec<(&'static str, u64)>,
    /// When each subscriber was handed an event.
    received: Vec<(&'static str, u64)>,
}

/// The pending events of one subscriber, which can stop answering.
#[derive(Debug, Clone)]
struct TestInbox {
    name: &'static str,
    pending: Arc<Mutex<Vec<Id>>>,
    available: Arc<AtomicBool>,
    behaviour: Arc<Mutex<Behaviour>>,
    record: Arc<Mutex<Record>>,
    started: Arc<Mutex<Option<Instant>>>,
}

impl TestInbox {
    fn add(&self, count: usize) {
        let mut pending = self.pending.lock().unwrap();
        for _ in 0..count {
            pending.push(Id::new_v7(Timestamp::from_unix_millis(0).unwrap()));
        }
    }
}

fn second(started: &Mutex<Option<Instant>>) -> u64 {
    let started = started.lock().unwrap().expect("delivery has not started");
    Instant::now().duration_since(started).as_secs()
}

impl EventInbox<TestEvent> for TestInbox {
    async fn pending(
        &self,
        _subscription: Subscription,
        limit: usize,
        _now: Timestamp,
    ) -> Result<Vec<PendingEvent<TestEvent>>, DeliveryError> {
        let at = second(&self.started);
        self.record.lock().unwrap().reads.push((self.name, at));
        if !self.available.load(Ordering::SeqCst) {
            return Err(DeliveryError {
                message: "error communicating with database: Connection reset by peer".into(),
            });
        }
        let pending = self.pending.lock().unwrap();
        Ok(pending
            .iter()
            .take(limit)
            .map(|&id| PendingEvent {
                id,
                event: TestEvent(id),
                attempts: 0,
            })
            .collect())
    }

    async fn acknowledge(
        &self,
        _subscriber: &'static str,
        event: Id,
        _at: Timestamp,
    ) -> Result<(), DeliveryError> {
        self.pending.lock().unwrap().retain(|&id| id != event);
        Ok(())
    }

    async fn record_failure(
        &self,
        _subscriber: &'static str,
        _event: Id,
        _attempts: u32,
        _retry_at: Timestamp,
    ) -> Result<(), DeliveryError> {
        Ok(())
    }
}

/// Notes when it is handed each event, and does what its [`Behaviour`] says.
#[derive(Debug, Clone)]
struct TestHandler {
    name: &'static str,
    behaviour: Behaviour,
    record: Arc<Mutex<Record>>,
    started: Arc<Mutex<Option<Instant>>>,
}

impl EventHandler<TestEvent> for TestHandler {
    fn subscription(&self) -> Subscription {
        Subscription {
            name: self.name,
            kinds: &["TestEvent"],
        }
    }

    async fn handle(&self, event: &TestEvent) -> Result<(), HandlerError> {
        match self.behaviour {
            Behaviour::Hangs => std::future::pending::<()>().await,
            Behaviour::PanicsWith(id) if id == event.0 => panic!("a bug in the subscriber"),
            Behaviour::PanicsWith(_) | Behaviour::Works => {}
        }
        let at = second(&self.started);
        self.record.lock().unwrap().received.push((self.name, at));
        Ok(())
    }
}

/// Something that happens while delivery runs.
#[derive(Debug, Clone, Copy)]
enum Later {
    StorageBack(Duration),
    Published(Duration),
    NewEvent(Duration),
}

/// What the steps of one delivery scenario set up and saw.
#[derive(Debug, Default)]
pub struct DeliveryScene {
    inboxes: Vec<TestInbox>,
    later: Vec<Later>,
    record: Arc<Mutex<Record>>,
    started: Arc<Mutex<Option<Instant>>>,
    logs: SharedBuffer,
}

impl DeliveryScene {
    fn subscriber(&mut self, name: &'static str) -> TestInbox {
        let inbox = TestInbox {
            name,
            pending: Arc::default(),
            available: Arc::new(AtomicBool::new(true)),
            behaviour: Arc::default(),
            record: Arc::clone(&self.record),
            started: Arc::clone(&self.started),
        };
        self.inboxes.push(inbox.clone());
        inbox
    }

    fn first(&self) -> &TestInbox {
        self.inboxes
            .iter()
            .find(|inbox| inbox.name == FIRST)
            .expect("the scenario has no subscriber")
    }

    fn handler(&self, inbox: &TestInbox) -> TestHandler {
        TestHandler {
            name: inbox.name,
            behaviour: *inbox.behaviour.lock().unwrap(),
            record: Arc::clone(&self.record),
            started: Arc::clone(&self.started),
        }
    }

    fn lines(&self) -> Vec<String> {
        self.logs.text().lines().map(str::to_owned).collect()
    }
}

#[given(expr = "un suscriptor con {int} eventos pendientes")]
fn a_subscriber(world: &mut WiringWorld, count: usize) {
    world.delivery.subscriber(FIRST).add(count);
}

#[given("otro suscriptor cuyo almacenamiento no responde")]
fn another_failing(world: &mut WiringWorld) {
    let inbox = world.delivery.subscriber(OTHER);
    inbox.add(1);
    inbox.available.store(false, Ordering::SeqCst);
}

#[given("otro suscriptor que no termina nunca con su evento")]
fn another_hanging(world: &mut WiringWorld) {
    let inbox = world.delivery.subscriber(OTHER);
    inbox.add(1);
    *inbox.behaviour.lock().unwrap() = Behaviour::Hangs;
}

#[given("que el suscriptor entra en pánico con el primero")]
fn panics_with_the_first(world: &mut WiringWorld) {
    let inbox = world.delivery.first();
    let id = inbox.pending.lock().unwrap()[0];
    *inbox.behaviour.lock().unwrap() = Behaviour::PanicsWith(id);
}

#[then(expr = "se escribe una línea de error que dice {string}")]
fn an_error_says(world: &mut WiringWorld, text: String) {
    let lines = lines_with(world, &text);
    assert!(!lines.is_empty(), "{:#?}", world.delivery.lines());
    assert!(
        lines.iter().all(|line| line.contains("ERROR")),
        "{lines:#?}"
    );
}

#[given("que el almacenamiento no responde")]
fn storage_down(world: &mut WiringWorld) {
    world
        .delivery
        .first()
        .available
        .store(false, Ordering::SeqCst);
}

#[given(expr = "que el almacenamiento vuelve en el segundo {int}")]
fn storage_back(world: &mut WiringWorld, at: u64) {
    world
        .delivery
        .later
        .push(Later::StorageBack(Duration::from_secs(at)));
}

#[given(expr = "que se publica un evento en el segundo {int}")]
fn published(world: &mut WiringWorld, at: u64) {
    world
        .delivery
        .later
        .push(Later::Published(Duration::from_secs(at)));
}

#[given(expr = "que al primero le llega otro evento a los {int} milisegundos")]
fn new_event(world: &mut WiringWorld, at: u64) {
    world
        .delivery
        .later
        .push(Later::NewEvent(Duration::from_millis(at)));
}

#[when(expr = "la entrega corre durante {int} segundos")]
fn delivery_runs(world: &mut WiringWorld, seconds: u64) {
    let scene = &world.delivery;
    let mut lanes = DeliveryLanes::new();
    for inbox in &scene.inboxes {
        lanes = lanes.with(inbox.clone(), ReportingHandler::new(scene.handler(inbox)));
    }
    let waker = DeliveryWaker::new();
    let first = scene.first().clone();
    let later = scene.later.clone();
    let started = Arc::clone(&scene.started);
    // The text format: the steps read its `field=value` pairs.
    let logs = log_subscriber(
        LogFilter::from_variable(None).unwrap(),
        LogFormat::Text,
        scene.logs.clone(),
    );
    // A paused clock needs a runtime on one thread, which cannot start
    // inside the one cucumber runs on.
    std::thread::scope(|threads| {
        threads.spawn(|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .start_paused(true)
                .build()
                .unwrap();
            runtime.block_on(
                async move {
                    *started.lock().unwrap() = Some(Instant::now());
                    for event in later {
                        let first = first.clone();
                        let waker = waker.clone();
                        tokio::spawn(async move {
                            match event {
                                Later::StorageBack(at) => {
                                    tokio::time::sleep(at).await;
                                    first.available.store(true, Ordering::SeqCst);
                                }
                                Later::Published(at) => {
                                    tokio::time::sleep(at).await;
                                    waker.wake();
                                }
                                Later::NewEvent(at) => {
                                    tokio::time::sleep(at).await;
                                    first.add(1);
                                }
                            }
                        });
                    }
                    let run = lanes.run(waker);
                    let _ = tokio::time::timeout(Duration::from_secs(seconds), run).await;
                }
                .with_subscriber(logs),
            );
        });
    });
}

fn received_at(world: &WiringWorld, at: u64) -> usize {
    world
        .delivery
        .record
        .lock()
        .unwrap()
        .received
        .iter()
        .filter(|&&(name, second)| name == FIRST && second == at)
        .count()
}

#[then(expr = "el suscriptor recibe los {int} eventos en el segundo {int}")]
fn receives_all(world: &mut WiringWorld, count: usize, at: u64) {
    receives(world, count, at);
}

#[then(expr = "el suscriptor recibe {int} evento en el segundo {int}")]
fn receives(world: &mut WiringWorld, count: usize, at: u64) {
    assert_eq!(
        received_at(world, at),
        count,
        "received: {:?}",
        world.delivery.record.lock().unwrap().received
    );
}

#[then("no se escribe ninguna línea de error")]
fn no_errors(world: &mut WiringWorld) {
    let lines = world.delivery.lines();
    assert!(
        lines.iter().all(|line| !line.contains("ERROR")),
        "{lines:#?}"
    );
}

#[then(regex = r"^el suscriptor intenta leer en los segundos (.+) y (\d+)$")]
fn reads_at(world: &mut WiringWorld, list: String, last: u64) {
    let mut expected: Vec<u64> = list
        .split(',')
        .filter(|second| !second.is_empty())
        .map(|second| second.trim().parse().unwrap())
        .collect();
    expected.push(last);
    let reads: Vec<u64> = world
        .delivery
        .record
        .lock()
        .unwrap()
        .reads
        .iter()
        .filter(|&&(name, _)| name == FIRST)
        .map(|&(_, second)| second)
        .collect();
    assert_eq!(reads, expected);
}

fn lines_with(world: &WiringWorld, message: &str) -> Vec<String> {
    world
        .delivery
        .lines()
        .into_iter()
        .filter(|line| line.contains(message))
        .collect()
}

#[then(expr = "se escriben {int} líneas de error de {string}")]
fn error_lines(world: &mut WiringWorld, count: usize, message: String) {
    let lines = lines_with(world, &message);
    assert_eq!(lines.len(), count, "{:#?}", world.delivery.lines());
    assert!(
        lines.iter().all(|line| line.contains("ERROR")),
        "{lines:#?}"
    );
    assert_eq!(world.delivery.lines().len(), count, "only those lines");
}

#[then("cada una nombra al suscriptor, el número de fallos seguidos y la espera")]
fn each_names(world: &mut WiringWorld) {
    let lines = lines_with(world, "delivering events failed");
    let mut wait = 1_000_u64;
    for (failures, line) in (1_u64..).zip(&lines) {
        assert!(line.contains(FIRST), "{line}");
        assert!(line.contains(&format!("failures={failures} ")), "{line}");
        assert!(line.contains(&format!("retry_in_ms={wait}")), "{line}");
        wait = (wait * 2).min(30_000);
    }
}

#[then(expr = "se escribe una línea de nivel {string} de {string} tras {int} fallos")]
fn one_line(world: &mut WiringWorld, level: String, message: String, failures: u64) {
    let lines = lines_with(world, &message);
    assert_eq!(lines.len(), 1, "{:#?}", world.delivery.lines());
    let line = &lines[0];
    assert!(line.contains(&level.to_uppercase()), "{line}");
    assert!(line.contains(FIRST), "{line}");
    assert!(line.contains(&format!("failures={failures}")), "{line}");
}
