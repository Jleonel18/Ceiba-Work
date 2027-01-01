//! Step definitions of the delivery of events. They drive the real use
//! cases of identity and projects and the server's own reaction.

use std::sync::atomic::Ordering;

use ceiba_identity::application::ports::AccountRepository;
use ceiba_identity::application::ports::OrganizationRepository as _;
use ceiba_identity::application::{
    AnswerOwnershipTransfer, ChangeOrganizationRole, ChangePassword, ChangePasswordCommand,
    DeactivateAccount, DeactivateAccountCommand, ExpelMember, FoundOrganization,
    FoundOrganizationCommand, JoinOrganization, LeaveOrganization, LogIn, LogInCommand,
    OfferOwnership, ReactivateAccount, ReadmitMember, RegisterWithTeamCode,
    RegisterWithTeamCodeCommand,
};
use ceiba_identity::domain::{
    AccountId as IdentityAccountId, IdentityEvent, LoginThrottlePolicy, OrganizationId,
    OrganizationRole, SessionPolicy, Username,
};
use ceiba_kernel::{
    Clock, DeliverPendingEvents, EventHandler, EventInbox, Id, IdGenerator, Language, Subscription,
    Timestamp,
};
use ceiba_projects::application::ports::ProjectRepository;
use ceiba_projects::application::{
    AddProjectMember, CreateProject, CreateProjectCommand, OpenProject, OpenProjectError,
};
use ceiba_projects::domain::{
    AccountId, OrganizationId as ProjectsOrganizationId, Project, ProjectEvent, ProjectKey,
    ProjectTemplate, Role,
};
use ceiba_security::RandomProjectCodeGenerator;
use ceiba_server::{
    IdentityOrganizationAccess, ORGANIZATION_STANDING, OrganizationStandingReaction,
};
use cucumber::{given, then, when};

use crate::ServerWorld;
use crate::support::{
    ClockIds, DiscardedEvents, FixedTeamCodes, Reaction, RecordingHandler, SwitchableProjects,
    TEAM_CODE,
};

/// The password of the accounts the scenarios create.
const PASSWORD: &str = "Clave-de-Prueba";
const NEW_PASSWORD: &str = "Otra-Clave-Nueva";

/// Enough to read every pending event of a scenario.
const EVERYTHING: usize = 10_000;

/// How long the storage of projects is down in the scenarios that bring it
/// back: enough for the first retry of a failed event to be due.
const RECOVERY_TIME: std::time::Duration = std::time::Duration::from_secs(60);

/// How many passes "everything was delivered" may take before giving up.
const MAX_PASSES: usize = 20;

// --- Helpers ---

fn organization(world: &ServerWorld) -> OrganizationId {
    world.organization.expect("an organization was founded")
}

fn projects_organization(world: &ServerWorld) -> ProjectsOrganizationId {
    ProjectsOrganizationId::new(organization(world).as_id())
}

fn ids(world: &ServerWorld) -> ClockIds {
    ClockIds::new(&world.clock)
}

fn projects(world: &ServerWorld) -> SwitchableProjects {
    SwitchableProjects::new(&world.projects, &world.projects_failing)
}

fn access(
    world: &ServerWorld,
) -> IdentityOrganizationAccess<
    ceiba_identity::testing::InMemoryAccountRepository,
    ceiba_identity::testing::InMemoryOrganizationRepository,
> {
    IdentityOrganizationAccess::new(world.accounts.clone(), world.accounts.organizations())
}

fn reaction(world: &ServerWorld) -> Reaction {
    OrganizationStandingReaction::new(
        projects(world),
        access(world),
        DiscardedEvents,
        world.clock.clone(),
        ids(world),
    )
}

async fn identity_account(world: &ServerWorld, username: &str) -> IdentityAccountId {
    world
        .accounts
        .find_by_username(&Username::new(username).unwrap())
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("the account {username} does not exist"))
        .id()
}

async fn account(world: &ServerWorld, username: &str) -> AccountId {
    AccountId::new(identity_account(world, username).await.as_id())
}

async fn project(world: &ServerWorld, key: &str) -> Project {
    world
        .projects
        .find_by_key(projects_organization(world), &ProjectKey::new(key).unwrap())
        .await
        .unwrap()
        .unwrap_or_else(|| panic!("the project {key} does not exist"))
}

fn email(username: &str) -> String {
    format!("{username}@ejemplo.com")
}

async fn found(world: &mut ServerWorld, username: &str) {
    let organizations = world.accounts.organizations();
    let founded = FoundOrganization::new(
        &organizations,
        &world.hasher,
        &DiscardedEvents,
        &world.clock,
        &ids(world),
        &FixedTeamCodes,
    )
    .execute(FoundOrganizationCommand {
        username: username.to_owned(),
        email: email(username),
        password: PASSWORD.to_owned(),
        organization_name: "Acme".to_owned(),
    })
    .await
    .unwrap();
    world.organization = Some(founded.organization_id);
}

async fn register(world: &ServerWorld, username: &str) {
    let organizations = world.accounts.organizations();
    RegisterWithTeamCode::new(
        &organizations,
        &world.hasher,
        &DiscardedEvents,
        &world.clock,
        &ids(world),
    )
    .execute(RegisterWithTeamCodeCommand {
        team_code: TEAM_CODE.to_owned(),
        username: username.to_owned(),
        email: email(username),
        password: PASSWORD.to_owned(),
    })
    .await
    .unwrap();
}

async fn expel(world: &ServerWorld, actor: &str, member: &str) {
    let organizations = world.accounts.organizations();
    ExpelMember::new(
        &world.accounts,
        &organizations,
        &DiscardedEvents,
        &world.clock,
        &ids(world),
    )
    .execute(
        identity_account(world, actor).await,
        organization(world),
        member,
    )
    .await
    .unwrap();
}

async fn readmit(world: &ServerWorld, actor: &str, member: &str) {
    let organizations = world.accounts.organizations();
    ReadmitMember::new(
        &world.accounts,
        &organizations,
        &DiscardedEvents,
        &world.clock,
        &ids(world),
    )
    .execute(
        identity_account(world, actor).await,
        organization(world),
        member,
    )
    .await
    .unwrap();
}

/// One pass of delivery by a server that has just started: a new inbox and
/// a new delivery over the same storage. Stores what it reports.
async fn deliver(world: &mut ServerWorld) {
    let inbox = world.accounts.event_inbox();
    let reaction = reaction(world);
    let handler = RecordingHandler {
        inner: &reaction,
        recorder: &world.recorder,
    };
    let batch = world.batch.unwrap_or(ceiba_kernel::DEFAULT_DELIVERY_BATCH);
    let report = DeliverPendingEvents::new(&inbox, &handler, &world.delivery_clock, batch)
        .execute::<IdentityEvent>()
        .await
        .unwrap();
    if report.failed > 0 {
        world.last_failure_at = Some(world.delivery_clock.now());
    }
    world.report = Some(report);
}

/// A pass at exactly `instant`.
async fn deliver_at(world: &mut ServerWorld, instant: &str) {
    world
        .delivery_clock
        .set(Timestamp::parse_rfc3339(instant).unwrap());
    deliver(world).await;
}

/// An instant after any wait, to see every event not yet delivered whether
/// it is waiting for a retry or not.
fn the_far_future() -> Timestamp {
    Timestamp::parse_rfc3339("9000-01-01T00:00:00Z").unwrap()
}

/// The identifier of the last expulsion stored.
fn last_expulsion(world: &ServerWorld) -> Id {
    world
        .accounts
        .stored_events()
        .iter()
        .rev()
        .find(|event| event.name() == "MemberExpelled")
        .expect("an expulsion was stored")
        .id()
}

async fn pending_count(world: &ServerWorld) -> usize {
    world
        .accounts
        .event_inbox()
        .pending(ORGANIZATION_STANDING, EVERYTHING, the_far_future())
        .await
        .unwrap()
        .len()
}

// --- Given ---

#[given(expr = "la organización {string} con {string} como owner")]
async fn organization_with_owner(world: &mut ServerWorld, _name: String, owner: String) {
    found(world, &owner).await;
}

#[given(expr = "que {string}, {string} y {string} pertenecen a {string}")]
async fn belong_to(
    world: &mut ServerWorld,
    first: String,
    second: String,
    third: String,
    _organization: String,
) {
    for username in [first, second, third] {
        register(world, &username).await;
    }
}

#[given(expr = "que {string} creó en {string} el proyecto {string} con la clave {string}")]
async fn created_project(
    world: &mut ServerWorld,
    creator: String,
    _organization: String,
    name: String,
    key: String,
) {
    let creator = account(world, &creator).await;
    CreateProject::new(
        &projects(world),
        &access(world),
        &DiscardedEvents,
        &world.clock,
        &ids(world),
        &RandomProjectCodeGenerator,
    )
    .execute(
        creator,
        projects_organization(world),
        CreateProjectCommand {
            name,
            key,
            template: ProjectTemplate::Scrum,
            language: Language::Spanish,
        },
    )
    .await
    .unwrap();
}

#[given(expr = "que {string} añadió a {string} al proyecto {string} como miembro")]
#[when(expr = "{string} añade a {string} al proyecto {string} como miembro")]
async fn added_member(world: &mut ServerWorld, actor: String, member: String, key: String) {
    let actor = account(world, &actor).await;
    let member = account(world, &member).await;
    let project = project(world, &key).await;
    AddProjectMember::new(
        &projects(world),
        &access(world),
        &DiscardedEvents,
        &world.clock,
        &ids(world),
    )
    .execute(
        actor,
        project.organization_id(),
        project.id(),
        member,
        Role::Member,
    )
    .await
    .unwrap();
}

#[given("que todos los eventos guardados hasta ahora ya se entregaron")]
async fn everything_delivered(world: &mut ServerWorld) {
    // Bounded: a delivery that never empties the inbox must not hang.
    for _ in 0..MAX_PASSES {
        if pending_count(world).await == 0 {
            break;
        }
        deliver(world).await;
    }
    assert_eq!(
        pending_count(world).await,
        0,
        "the events were not all delivered after {MAX_PASSES} passes"
    );
    world.recorder.forget_received();
    world.report = None;
}

#[given(expr = "que {string} expulsó a {string} de {string} y se entregaron los eventos")]
async fn expelled_and_delivered(
    world: &mut ServerWorld,
    actor: String,
    member: String,
    _organization: String,
) {
    expel(world, &actor, &member).await;
    deliver(world).await;
}

#[given(
    expr = "que {string} expulsó a {string} de {string} cuando el servidor todavía no entregaba eventos"
)]
async fn expelled_before_delivery_existed(
    world: &mut ServerWorld,
    actor: String,
    member: String,
    _organization: String,
) {
    expel(world, &actor, &member).await;
}

/// Expels `member` at an instant after the last expulsion that failed was
/// stored and before its retry is due. The use cases read their own clock
/// (it starts hours before the delivery clock), so the step puts it just
/// before the retry instant and checks the expulsion lands in between.
#[given(
    expr = "que {string} expulsó a {string} de {string} antes de que terminara la espera de ese evento"
)]
async fn expelled_before_the_wait_ends(
    world: &mut ServerWorld,
    actor: String,
    member: String,
    _organization: String,
) {
    let waiting = world.waiting_event.expect("an event is waiting");
    let waiting_at = world
        .accounts
        .stored_events()
        .iter()
        .find(|event| event.id() == waiting)
        .expect("the waiting event is stored")
        .occurred_at();
    let (_, retry_at) = world
        .accounts
        .event_inbox()
        .failure_of(ORGANIZATION_STANDING.name, waiting)
        .expect("the failure was recorded");
    world
        .clock
        .set(Timestamp::from_unix_millis(retry_at.as_unix_millis() - 10_000).unwrap());
    expel(world, &actor, &member).await;
    let occurred_at = world
        .accounts
        .stored_events()
        .iter()
        .rev()
        .find(|event| event.name() == "MemberExpelled")
        .expect("an expulsion was stored")
        .occurred_at();
    assert!(
        waiting_at < occurred_at && occurred_at < retry_at,
        "the expulsion at {occurred_at:?} is not between {waiting_at:?} and {retry_at:?}"
    );
}

#[given(expr = "que cada reacción tarda {int} minutos")]
async fn reactions_take_minutes(world: &mut ServerWorld, minutes: u64) {
    world.recorder.take_time(
        &world.delivery_clock,
        std::time::Duration::from_secs(minutes * 60),
    );
}

#[given(expr = "que {string} expulsó a {string} de {string}")]
async fn expelled(world: &mut ServerWorld, actor: String, member: String, _organization: String) {
    expel(world, &actor, &member).await;
}

#[given("que el almacenamiento de projects falla")]
async fn projects_storage_fails(world: &mut ServerWorld) {
    world.projects_failing.store(true, Ordering::SeqCst);
}

#[given(expr = "que la reacción a la expulsión de {string} falla")]
async fn reaction_to_expulsion_fails(world: &mut ServerWorld, username: String) {
    let account = identity_account(world, &username).await;
    world.recorder.fail_expulsion_of(account);
}

#[given(expr = "que cada pasada entrega como mucho {int} evento(s)")]
async fn batch_is(world: &mut ServerWorld, batch: usize) {
    world.batch = Some(batch);
}

#[given(expr = "que la entrega falló a las {string}")]
async fn delivery_failed_at(world: &mut ServerWorld, instant: String) {
    deliver_at(world, &instant).await;
    let report = world.report.expect("a pass was made");
    assert!(report.failed > 0, "the pass did not fail: {report:?}");
}

#[given(expr = "que la entrega de ese evento ya falló {int} vez/veces")]
async fn delivery_already_failed(world: &mut ServerWorld, times: u32) {
    let event = last_expulsion(world);
    world.waiting_event = Some(event);
    let inbox = world.accounts.event_inbox();
    for attempt in 1..=times {
        if attempt > 1 {
            // The next attempt is made when the event stops waiting.
            let (_, retry_at) = inbox
                .failure_of(ORGANIZATION_STANDING.name, event)
                .expect("the failure was recorded");
            world.delivery_clock.set(retry_at);
        }
        deliver(world).await;
        let report = world.report.expect("a pass was made");
        assert_eq!((report.delivered, report.failed), (0, 1));
    }
    let (attempts, _) = inbox
        .failure_of(ORGANIZATION_STANDING.name, event)
        .expect("the failure was recorded");
    assert_eq!(attempts, times);
}

#[given(
    "que la reacción se hizo pero el servidor se cayó antes de marcar el evento como entregado"
)]
async fn reacted_but_crashed(world: &mut ServerWorld) {
    let pending = world
        .accounts
        .event_inbox()
        .pending(ORGANIZATION_STANDING, EVERYTHING, the_far_future())
        .await
        .unwrap();
    let reaction = reaction(world);
    for pending in pending {
        reaction.handle(&pending.event).await.unwrap();
    }
    // The server went down here: nothing was acknowledged.
    world.project_events_before = Some(world.projects.stored_events().len());
}

#[given(expr = "que hay {int} eventos pendientes para {string}")]
async fn many_pending(world: &mut ServerWorld, count: usize, _subscriber: String) {
    let ids = ids(world);
    let organization = organization(world);
    let events: Vec<IdentityEvent> = (0..count)
        .map(|_| IdentityEvent::MemberJoinedOrganization {
            event_id: ids.generate(),
            organization_id: organization,
            account_id: IdentityAccountId::new(ids.generate()),
            occurred_at: ceiba_kernel::Clock::now(&world.clock),
        })
        .collect();
    world.accounts.append_events_directly(&events);
}

// --- When ---

async fn change_organization_role(
    world: &ServerWorld,
    actor: &str,
    member: &str,
    role: OrganizationRole,
) {
    let actor = identity_account(world, actor).await;
    let organizations = world.accounts.organizations();
    ChangeOrganizationRole::new(
        &world.accounts,
        &organizations,
        &DiscardedEvents,
        &world.clock,
        &ids(world),
    )
    .execute(actor, organization(world), member, role)
    .await
    .unwrap();
}

#[when(expr = "{string} nombra admin a {string} en {string}")]
async fn appoints_admin(
    world: &mut ServerWorld,
    actor: String,
    member: String,
    _organization: String,
) {
    change_organization_role(world, &actor, &member, OrganizationRole::Admin).await;
}

#[when(expr = "{string} quita como admin a {string} en {string}")]
async fn removes_admin(
    world: &mut ServerWorld,
    actor: String,
    member: String,
    _organization: String,
) {
    change_organization_role(world, &actor, &member, OrganizationRole::Member).await;
}

#[when(expr = "{string} transfiere la propiedad de {string} a {string}, que la acepta")]
async fn transfers_the_ownership(
    world: &mut ServerWorld,
    owner: String,
    _organization: String,
    recipient: String,
) {
    let owner = identity_account(world, &owner).await;
    let accepting = identity_account(world, &recipient).await;
    let organizations = world.accounts.organizations();
    let ids = ids(world);
    OfferOwnership::new(
        &world.accounts,
        &organizations,
        &DiscardedEvents,
        &world.clock,
        &ids,
    )
    .execute(owner, organization(world), &recipient)
    .await
    .unwrap();
    let transfer = organizations
        .find_ownership_transfer(organization(world))
        .await
        .unwrap()
        .expect("the ownership was offered");
    AnswerOwnershipTransfer::new(
        &world.accounts,
        &organizations,
        &DiscardedEvents,
        &world.clock,
        &ids,
    )
    .accept(accepting, organization(world), transfer.id())
    .await
    .unwrap();
}

#[then(expr = "{string} sigue siendo miembro del proyecto {string}, no admin")]
async fn is_still_a_project_member(world: &mut ServerWorld, username: String, key: String) {
    let project = project(world, &key).await;
    let membership = world
        .projects
        .find_membership(project.id(), account(world, &username).await)
        .await
        .unwrap();
    assert_eq!(
        membership.map(|membership| membership.role()),
        Some(Role::Member),
        "{username} is not a plain member of {key}"
    );
}

#[when(expr = "{string} expulsa a {string} de {string}")]
async fn expels(world: &mut ServerWorld, actor: String, member: String, _organization: String) {
    expel(world, &actor, &member).await;
}

#[when(expr = "{string} readmite a {string} en {string}")]
async fn readmits(world: &mut ServerWorld, actor: String, member: String, _organization: String) {
    readmit(world, &actor, &member).await;
}

#[when(expr = "{string} sale de {string}")]
async fn leaves(world: &mut ServerWorld, member: String, _organization: String) {
    LeaveOrganization::new(
        &world.accounts,
        &world.accounts.organizations(),
        &DiscardedEvents,
        &world.clock,
        &ids(world),
    )
    .execute(identity_account(world, &member).await, organization(world))
    .await
    .unwrap();
}

#[when(expr = "{string} vuelve a {string} con el código del equipo")]
async fn comes_back(world: &mut ServerWorld, member: String, _organization: String) {
    JoinOrganization::new(
        &world.accounts,
        &world.accounts.organizations(),
        &DiscardedEvents,
        &world.clock,
        &ids(world),
    )
    .execute(identity_account(world, &member).await, TEAM_CODE)
    .await
    .unwrap();
}

#[when(expr = "{string} se registra en {string} con el código del equipo")]
async fn registers_with_team_code(
    world: &mut ServerWorld,
    username: String,
    _organization: String,
) {
    register(world, &username).await;
}

type WorldLogIn<'w> = LogIn<
    'w,
    ceiba_identity::testing::InMemoryAccountRepository,
    ceiba_identity::testing::InMemorySessionRepository,
    ceiba_identity::testing::InMemoryLoginAttemptRepository,
    ceiba_identity::testing::InMemoryKnownDeviceRepository,
    ceiba_identity::testing::FakePasswordHasher,
    ceiba_identity::testing::FakeSessionTokens,
    DiscardedEvents,
    crate::support::TickingClock,
    ClockIds,
>;

fn log_in<'w>(world: &'w ServerWorld, ids: &'w ClockIds) -> WorldLogIn<'w> {
    LogIn::new(
        &world.accounts,
        &world.sessions,
        &world.login_attempts,
        &world.known_devices,
        &world.hasher,
        &world.tokens,
        &DiscardedEvents,
        &world.clock,
        ids,
        SessionPolicy::default(),
        LoginThrottlePolicy::default(),
    )
}

fn log_in_command(username: &str) -> LogInCommand {
    LogInCommand {
        username: username.to_owned(),
        password: PASSWORD.to_owned(),
        device: Some("portátil".to_owned()),
        device_token: None,
    }
}

#[when(expr = "{string} desactiva su cuenta")]
async fn deactivates(world: &mut ServerWorld, username: String) {
    let ids = ids(world);
    let session = log_in(world, &ids)
        .execute(log_in_command(&username))
        .await
        .unwrap()
        .session_id;
    DeactivateAccount::new(
        &world.accounts,
        &world.accounts.organizations(),
        &world.sessions,
        &ceiba_identity::testing::InMemoryAccessTokenRepository::default(),
        &world.login_attempts,
        &world.known_devices,
        &world.hasher,
        &world.tokens,
        &DiscardedEvents,
        &world.clock,
        &ids,
        LoginThrottlePolicy::default(),
    )
    .execute(
        identity_account(world, &username).await,
        session,
        DeactivateAccountCommand {
            password: PASSWORD.to_owned(),
            device_token: None,
        },
    )
    .await
    .unwrap();
}

#[given(expr = "que {string} desactivó su cuenta y se entregaron los eventos")]
async fn deactivated_and_delivered(world: &mut ServerWorld, username: String) {
    deactivates(world, username).await;
    deliver(world).await;
}

#[when(expr = "{string} reactiva su cuenta")]
async fn reactivates(world: &mut ServerWorld, username: String) {
    let ids = ids(world);
    ReactivateAccount::new(
        log_in(world, &ids),
        &world.accounts,
        &world.accounts.organizations(),
        &DiscardedEvents,
        &world.clock,
        &ids,
    )
    .execute(log_in_command(&username))
    .await
    .unwrap();
}

#[when(expr = "{string} cambia su contraseña")]
async fn changes_password(world: &mut ServerWorld, username: String) {
    let logged_in = log_in(world, &ids(world))
        .execute(log_in_command(&username))
        .await
        .unwrap();
    ChangePassword::new(
        &world.accounts,
        &world.sessions,
        &world.login_attempts,
        &world.known_devices,
        &world.hasher,
        &world.tokens,
        &DiscardedEvents,
        &world.clock,
        &ids(world),
        LoginThrottlePolicy::default(),
    )
    .execute(
        identity_account(world, &username).await,
        logged_in.session_id,
        ChangePasswordCommand {
            current_password: PASSWORD.to_owned(),
            new_password: NEW_PASSWORD.to_owned(),
            device_token: None,
        },
    )
    .await
    .unwrap();
}

#[when("se entregan los eventos pendientes")]
async fn deliver_pending(world: &mut ServerWorld) {
    deliver(world).await;
}

#[when(expr = "se entregan los eventos pendientes a las {string}")]
async fn deliver_pending_at(world: &mut ServerWorld, instant: String) {
    deliver_at(world, &instant).await;
}

#[when("se entregan los eventos pendientes cuando toca su siguiente intento")]
async fn deliver_when_retry_is_due(world: &mut ServerWorld) {
    let event = world.waiting_event.unwrap_or_else(|| last_expulsion(world));
    let (_, retry_at) = world
        .accounts
        .event_inbox()
        .failure_of(ORGANIZATION_STANDING.name, event)
        .expect("the failure was recorded");
    world.delivery_clock.set(retry_at);
    deliver(world).await;
}

#[when(expr = "se hacen {int} pasadas de entrega seguidas")]
async fn passes_in_a_row(world: &mut ServerWorld, passes: usize) {
    for _ in 0..passes {
        deliver(world).await;
    }
}

#[when(expr = "la reacción a la expulsión de {string} vuelve a funcionar")]
async fn reaction_to_expulsion_works_again(world: &mut ServerWorld, username: String) {
    let account = identity_account(world, &username).await;
    world.recorder.recover_expulsion_of(account);
}

#[when("se hace una pasada de entrega")]
async fn one_pass(world: &mut ServerWorld) {
    deliver(world).await;
}

#[when("el servidor arranca y entrega los eventos pendientes")]
async fn server_starts_and_delivers(world: &mut ServerWorld) {
    // A new process: a new inbox and a new delivery over the same storage.
    deliver(world).await;
}

#[when("el almacenamiento de projects vuelve a funcionar")]
async fn projects_storage_works_again(world: &mut ServerWorld) {
    world.projects_failing.store(false, Ordering::SeqCst);
    // It takes a while to come back: more than the longest wait a handful
    // of failures can add up to, so a failed event is due again.
    world.delivery_clock.advance(RECOVERY_TIME);
}

#[when("dos procesos del servidor entregan a la vez los eventos pendientes")]
async fn two_processes_deliver(world: &mut ServerWorld) {
    let first_inbox = world.accounts.event_inbox();
    let second_inbox = world.accounts.event_inbox();
    let reaction = reaction(world);
    let handler = RecordingHandler {
        inner: &reaction,
        recorder: &world.recorder,
    };
    let batch = ceiba_kernel::DEFAULT_DELIVERY_BATCH;
    let clock = &world.delivery_clock;
    let first = DeliverPendingEvents::new(&first_inbox, &handler, clock, batch);
    let second = DeliverPendingEvents::new(&second_inbox, &handler, clock, batch);
    let (first, second) = futures::join!(
        first.execute::<IdentityEvent>(),
        second.execute::<IdentityEvent>()
    );
    first.unwrap();
    world.report = Some(second.unwrap());
}

// --- Then ---

#[then(expr = "{string} no es miembro del proyecto {string}")]
async fn is_not_member(world: &mut ServerWorld, username: String, key: String) {
    let project = project(world, &key).await;
    let membership = world
        .projects
        .find_membership(project.id(), account(world, &username).await)
        .await
        .unwrap();
    assert!(
        membership.is_none(),
        "{username} is still a member of {key}"
    );
}

#[then(expr = "{string} es admin del proyecto {string}")]
async fn is_admin(world: &mut ServerWorld, username: String, key: String) {
    let project = project(world, &key).await;
    let membership = world
        .projects
        .find_membership(project.id(), account(world, &username).await)
        .await
        .unwrap();
    assert_eq!(
        membership.map(|membership| membership.role()),
        Some(Role::Admin),
        "{username} is not an admin of {key}"
    );
}

#[then(expr = "el proyecto {string} tiene {int} miembros")]
async fn member_count(world: &mut ServerWorld, key: String, expected: usize) {
    let project = project(world, &key).await;
    let members = world.projects.find_memberships(project.id()).await.unwrap();
    assert_eq!(members.len(), expected);
}

#[then(expr = "no queda ningún evento pendiente para {string}")]
async fn nothing_pending(world: &mut ServerWorld, _subscriber: String) {
    assert_eq!(pending_count(world).await, 0);
}

#[then(expr = "hay {int} evento(s) pendiente(s) para {string}")]
async fn pending(world: &mut ServerWorld, expected: usize, _subscriber: String) {
    assert_eq!(pending_count(world).await, expected);
}

#[then(expr = "{string} no puede abrir el proyecto {string}")]
async fn cannot_open(world: &mut ServerWorld, username: String, key: String) {
    let opened = OpenProject::new(&projects(world), &access(world))
        .execute(
            account(world, &username).await,
            projects_organization(world),
            &key,
        )
        .await;
    // Whoever may no longer work in the organization (expelled) is "not
    // allowed", even before the cleanup deletes the membership (D25).
    assert!(
        matches!(opened, Err(OpenProjectError::NotAllowed)),
        "{username} should not be allowed to open {key}, got {opened:?}"
    );
}

#[then(expr = "el proyecto {string} todavía guarda la membresía de {string}")]
async fn still_stores_membership(world: &mut ServerWorld, key: String, username: String) {
    let project = project(world, &key).await;
    let membership = world
        .projects
        .find_membership(project.id(), account(world, &username).await)
        .await
        .unwrap();
    assert!(
        membership.is_some(),
        "{key} no longer stores the membership of {username}"
    );
}

#[then(expr = "la copia de projects dice que {string} puede trabajar en {string}")]
async fn copy_says_may_work(world: &mut ServerWorld, username: String, _organization: String) {
    let standing = world
        .projects
        .find_standing(
            projects_organization(world),
            account(world, &username).await,
        )
        .await
        .unwrap();
    assert!(
        standing.is_some_and(|standing| standing.may_work()),
        "the copy of projects does not say that {username} may work"
    );
}

#[then(expr = "la copia de projects dice que {string} no puede trabajar en {string}")]
async fn copy_says_may_not_work(world: &mut ServerWorld, username: String, _organization: String) {
    let standing = world
        .projects
        .find_standing(
            projects_organization(world),
            account(world, &username).await,
        )
        .await
        .unwrap();
    assert!(
        standing.is_some_and(|standing| !standing.may_work()),
        "the copy of projects does not say that {username} may not work"
    );
}

#[then(expr = "se emite el evento {string} del proyecto {string} por {string} para {string}")]
async fn event_emitted(
    world: &mut ServerWorld,
    name: String,
    key: String,
    actor: String,
    member: String,
) {
    assert_eq!(name, "MemberRemoved", "only this event is checked here");
    let project = project(world, &key).await;
    let actor = account(world, &actor).await;
    let member = account(world, &member).await;
    let found = world.projects.stored_events().iter().any(|event| {
        matches!(event, ProjectEvent::MemberRemoved { project_id, account_id, removed_by, .. }
            if *project_id == project.id() && *account_id == member && *removed_by == actor)
    });
    assert!(
        found,
        "no {name} event of {key} for that member by that actor"
    );
}

#[then(expr = "no se emite ningún evento nuevo del proyecto {string}")]
async fn no_new_event(world: &mut ServerWorld, _key: String) {
    let before = world
        .project_events_before
        .expect("the scenario marked the events stored so far");
    assert_eq!(world.projects.stored_events().len(), before);
}

#[then(expr = "la entrega informa {int} evento(s) fallido(s)")]
async fn reports_failed(world: &mut ServerWorld, failed: usize) {
    let report = world.report.expect("a delivery was made");
    assert_eq!(report.failed, failed);
}

#[then(expr = "la entrega informa {int} evento(s) entregado(s) y {int} fallido(s)")]
async fn reports_delivered_and_failed(world: &mut ServerWorld, delivered: usize, failed: usize) {
    let report = world.report.expect("a delivery was made");
    assert_eq!((report.delivered, report.failed), (delivered, failed));
}

#[then(expr = "la entrega informa {int} evento(s) entregado(s)")]
async fn reports_delivered(world: &mut ServerWorld, delivered: usize) {
    let report = world.report.expect("a delivery was made");
    assert_eq!(report.delivered, delivered);
}

#[then(expr = "el suscriptor recibió primero {string} y después {string}")]
async fn received_in_order(world: &mut ServerWorld, first: String, second: String) {
    assert_eq!(world.recorder.received(), [first.as_str(), second.as_str()]);
}

#[then(expr = "el siguiente intento es {int} segundo(s) después del último fallo")]
async fn next_attempt_after(world: &mut ServerWorld, seconds: i64) {
    let event = last_expulsion(world);
    let (_, retry_at) = world
        .accounts
        .event_inbox()
        .failure_of(ORGANIZATION_STANDING.name, event)
        .expect("the failure was recorded");
    let failed_at = world.last_failure_at.expect("a pass failed");
    assert_eq!(
        retry_at.as_unix_millis() - failed_at.as_unix_millis(),
        seconds * 1000
    );
}

#[then("el evento sigue pendiente sin espera para otro suscriptor")]
async fn pending_without_wait_for_another(world: &mut ServerWorld) {
    let inbox = world.accounts.event_inbox();
    let now = world.delivery_clock.now();
    // The one that failed is waiting...
    let waiting = inbox
        .pending(ORGANIZATION_STANDING, EVERYTHING, now)
        .await
        .unwrap();
    assert!(waiting.is_empty(), "the event is not waiting: {waiting:?}");
    // ...another subscriber of the same events is not.
    let other = Subscription {
        name: "other.subscriber",
        kinds: ORGANIZATION_STANDING.kinds,
    };
    let pending = inbox.pending(other, EVERYTHING, now).await.unwrap();
    // (It has not handled the earlier events either, so it sees those too.)
    let event = pending
        .iter()
        .find(|pending| pending.id == last_expulsion(world))
        .expect("the event is pending for the other subscriber");
    assert_eq!(event.attempts, 0);
}
