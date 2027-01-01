//! Scenarios of the notifications plugin (E9-1, E9-2).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::Duration;

use ceiba_kernel::{Clock, Id, IdGenerator, SystemClock, Timestamp, UuidV7Generator};
use ceiba_notifications::application::ports::{Core, NotificationRepository, StorageError};
use ceiba_notifications::application::{
    Bell, BellError, BellItem, CountUnread, MarkNotificationsRead, NotifyActivity, Relay,
    TakeForRelay, UnreadIn, ViewBell,
};
use ceiba_notifications::domain::{
    AccountId, Activity, CommentId, IssueId, IssueNow, NotificationId, OrganizationId, ProjectId,
    What,
};
use ceiba_notifications::testing::InMemoryNotificationRepository;
use cucumber::{World, given, then, when};

fn new_id() -> Id {
    UuidV7Generator::new(SystemClock).generate()
}

#[derive(Debug, Clone)]
struct StoredIssue {
    id: IssueId,
    title: String,
    assignee: Option<AccountId>,
    description: Option<String>,
    comments: BTreeMap<CommentId, String>,
    deleted: bool,
}

/// The time of the scenario.
struct Now(Timestamp);

impl Clock for Now {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// What the modules would answer.
#[derive(Debug, Default)]
struct FakeCore {
    chosen: bool,
    /// The project turned it off (E11-3).
    off: bool,
    accounts: BTreeMap<String, AccountId>,
    in_organization: BTreeSet<AccountId>,
    /// The one of the scenario, which comes first.
    organization: Option<OrganizationId>,
    /// Another one (E9-3), and who works in it.
    other: Option<(OrganizationId, BTreeSet<AccountId>)>,
    /// The other one does not use the plugin.
    other_without: bool,
    in_project: BTreeSet<AccountId>,
    issues: BTreeMap<u32, StoredIssue>,
    watchers: Mutex<BTreeMap<IssueId, BTreeSet<AccountId>>>,
}

impl Core for FakeCore {
    async fn is_chosen(&self, organization: OrganizationId) -> Result<bool, StorageError> {
        let other = self
            .other
            .as_ref()
            .is_some_and(|(id, _)| *id == organization);
        Ok(self.chosen && !(other && self.other_without))
    }

    async fn organizations_of(
        &self,
        account: AccountId,
    ) -> Result<Vec<OrganizationId>, StorageError> {
        let own = self
            .organization
            .filter(|_| self.in_organization.contains(&account));
        let other = self.other.iter();
        let other = other.filter(|(_, people)| people.contains(&account));
        Ok(own.into_iter().chain(other.map(|(id, _)| *id)).collect())
    }

    async fn is_on(&self, _: OrganizationId, _: ProjectId) -> Result<bool, StorageError> {
        Ok(self.chosen && !self.off)
    }

    async fn belongs(&self, account: AccountId, _: OrganizationId) -> Result<bool, StorageError> {
        Ok(self.in_organization.contains(&account))
    }

    async fn project_key(
        &self,
        account: AccountId,
        _: OrganizationId,
        _: ProjectId,
    ) -> Result<Option<String>, StorageError> {
        let sees = self.in_project.contains(&account);
        Ok(sees.then(|| "TIE".to_owned()))
    }

    async fn issue(&self, activity: &Activity) -> Result<Option<IssueNow>, StorageError> {
        let watchers = self.watchers.lock().unwrap();
        Ok(self
            .issues
            .iter()
            .find(|(_, issue)| issue.id == activity.issue_id && !issue.deleted)
            .map(|(number, issue)| IssueNow {
                number: *number,
                title: issue.title.clone(),
                assignee: issue.assignee,
                watchers: watchers
                    .get(&issue.id)
                    .map(|accounts| accounts.iter().copied().collect())
                    .unwrap_or_default(),
                text: match &activity.what {
                    What::Created => issue.description.clone(),
                    What::Commented { comment } => issue.comments.get(comment).cloned(),
                    _ => None,
                },
            }))
    }

    async fn follow(&self, account: AccountId, activity: &Activity) -> Result<(), StorageError> {
        let mut watchers = self.watchers.lock().unwrap();
        watchers
            .entry(activity.issue_id)
            .or_default()
            .insert(account);
        Ok(())
    }

    async fn account_named(&self, username: &str) -> Result<Option<AccountId>, StorageError> {
        Ok(self.accounts.get(username).copied())
    }

    async fn username(&self, account: AccountId) -> Result<Option<String>, StorageError> {
        let mut accounts = self.accounts.iter();
        let found = accounts.find(|(_, known)| **known == account);
        Ok(found.map(|(name, _)| name.clone()))
    }
}

#[derive(Debug, World)]
#[world(init = Self::new)]
struct NotificationsWorld {
    core: FakeCore,
    notifications: InMemoryNotificationRepository,
    organization: OrganizationId,
    project: ProjectId,
    now: Timestamp,
    last: Option<Activity>,
}

impl NotificationsWorld {
    fn new() -> Self {
        let organization = OrganizationId::new(new_id());
        Self {
            core: FakeCore {
                organization: Some(organization),
                ..FakeCore::default()
            },
            notifications: InMemoryNotificationRepository::new(),
            organization,
            project: ProjectId::new(new_id()),
            now: Timestamp::UNIX_EPOCH,
            last: None,
        }
    }

    fn account(&mut self, name: &str) -> AccountId {
        *self
            .core
            .accounts
            .entry(name.to_owned())
            .or_insert_with(|| AccountId::new(new_id()))
    }

    fn activity(&mut self, actor: &str, number: u32, what: What) -> Activity {
        self.now = self.now.saturating_add(Duration::from_secs(1));
        Activity {
            event_id: new_id(),
            organization_id: self.organization,
            project_id: self.project,
            issue_id: self.core.issues[&number].id,
            actor_id: self.account(actor),
            occurred_at: self.now,
            what,
        }
    }

    async fn deliver(&mut self, activity: Activity) {
        let ids = UuidV7Generator::new(SystemClock);
        NotifyActivity::new(&self.notifications, &self.core, &Now(self.now), &ids)
            .execute(&activity)
            .await
            .unwrap();
        self.last = Some(activity);
    }

    fn issue(&mut self, number: u32) -> &mut StoredIssue {
        self.core.issues.get_mut(&number).unwrap()
    }

    async fn create(&mut self, actor: &str, number: u32, title: &str, description: Option<&str>) {
        let issue = StoredIssue {
            id: IssueId::new(new_id()),
            title: title.to_owned(),
            assignee: None,
            description: description.map(str::to_owned),
            comments: BTreeMap::new(),
            deleted: false,
        };
        self.core.issues.insert(number, issue);
        let activity = self.activity(actor, number, What::Created);
        self.deliver(activity).await;
    }

    async fn comment(&mut self, actor: &str, number: u32, text: &str) {
        let comment = CommentId::new(new_id());
        self.issue(number).comments.insert(comment, text.to_owned());
        let activity = self.activity(actor, number, What::Commented { comment });
        self.deliver(activity).await;
    }

    async fn view(&mut self, name: &str) -> Result<Bell, BellError> {
        let actor = self.account(name);
        ViewBell::new(&self.notifications, &self.core)
            .execute(actor, self.organization)
            .await
    }

    async fn items(&mut self, name: &str) -> Vec<BellItem> {
        match self.view(name).await.unwrap() {
            Bell::On(items) => items,
            Bell::Off => Vec::new(),
        }
    }

    /// Does `what` in the other organization (E9-3).
    async fn in_the_other(&mut self, what: impl AsyncFnOnce(&mut Self)) {
        let (other, _) = self.core.other.as_ref().expect("another organization");
        let own = std::mem::replace(&mut self.organization, *other);
        what(self).await;
        self.organization = own;
    }

    async fn unread_per_organization(&mut self, name: &str) -> Vec<UnreadIn> {
        let actor = self.account(name);
        CountUnread::new(&self.notifications, &self.core)
            .execute(actor)
            .await
            .unwrap()
    }

    async fn relay(&mut self) -> Option<Relay> {
        TakeForRelay::new(&self.notifications, &self.core, &Now(self.now))
            .execute()
            .await
            .unwrap()
    }

    async fn mark(&mut self, name: &str, ids: &[NotificationId]) {
        let actor = self.account(name);
        MarkNotificationsRead::new(&self.notifications, &self.core, &SystemClock)
            .execute(actor, self.organization, ids)
            .await
            .unwrap();
    }
}

/// «actor reason number status», as the scenarios write a notification.
fn told(item: &BellItem) -> String {
    let shown = &item.notification;
    assert_eq!(item.issue_key, format!("TIE-{}", shown.issue_number));
    assert!(!shown.issue_title.is_empty());
    let mut told = format!(
        "{} {} {}",
        shown.actor_name,
        shown.reason.id(),
        shown.issue_number
    );
    if let Some(status) = shown.reason.status() {
        told.push(' ');
        told.push_str(status);
    }
    told
}

fn unread(items: &[BellItem]) -> usize {
    let unread = |item: &&BellItem| item.notification.read_at.is_none();
    items.iter().filter(unread).count()
}

#[given(expr = "el proyecto {string} con los miembros {string}, {string} y {string}")]
async fn project(
    world: &mut NotificationsWorld,
    _name: String,
    first: String,
    second: String,
    third: String,
) {
    for name in [first, second, third] {
        let account = world.account(&name);
        world.core.in_organization.insert(account);
        world.core.in_project.insert(account);
    }
}

#[given("que la organización usa el plugin de avisos")]
#[when("la organización vuelve a usar el plugin de avisos")]
async fn uses_plugin(world: &mut NotificationsWorld) {
    world.core.chosen = true;
}

#[given("que el proyecto tiene apagados los avisos")]
#[when("el proyecto apaga los avisos")]
async fn turned_off(world: &mut NotificationsWorld) {
    world.core.off = true;
}

#[given("que la organización no usa el plugin de avisos")]
#[when("la organización deja de usar el plugin de avisos")]
async fn does_not_use_plugin(world: &mut NotificationsWorld) {
    world.core.chosen = false;
}

#[given(expr = "la tarea {int} {string} creada por {string}")]
async fn issue_created(world: &mut NotificationsWorld, number: u32, title: String, actor: String) {
    world.create(&actor, number, &title, None).await;
}

#[when(expr = "{string} crea la tarea {int} {string} con la descripción {string}")]
async fn creates_issue(
    world: &mut NotificationsWorld,
    actor: String,
    number: u32,
    title: String,
    description: String,
) {
    world
        .create(&actor, number, &title, Some(&description))
        .await;
}

#[when(expr = "{string} asigna la tarea {int} a {string}")]
async fn assigns(world: &mut NotificationsWorld, actor: String, number: u32, to: String) {
    let to = world.account(&to);
    world.issue(number).assignee = Some(to);
    let activity = world.activity(&actor, number, What::Assigned { to });
    world.deliver(activity).await;
}

#[when(expr = "{string} asigna la tarea {int} a {string} y enseguida a {string}")]
async fn assigns_twice(
    world: &mut NotificationsWorld,
    actor: String,
    number: u32,
    first: String,
    second: String,
) {
    let first = world.account(&first);
    let to = world.account(&second);
    world.issue(number).assignee = Some(to);
    for to in [first, to] {
        let activity = world.activity(&actor, number, What::Assigned { to });
        world.deliver(activity).await;
    }
}

#[given(expr = "que la tarea {int} está asignada a {string}")]
async fn already_assigned(world: &mut NotificationsWorld, number: u32, to: String) {
    let to = world.account(&to);
    world.issue(number).assignee = Some(to);
}

#[when(expr = "{string} pasa la tarea {int} a {string}")]
async fn moves(world: &mut NotificationsWorld, actor: String, number: u32, to: String) {
    let activity = world.activity(&actor, number, What::StatusChanged { to });
    world.deliver(activity).await;
}

#[when(expr = "{string} adjunta un archivo a la tarea {int}")]
async fn attaches(world: &mut NotificationsWorld, actor: String, number: u32) {
    let activity = world.activity(&actor, number, What::Attached);
    world.deliver(activity).await;
}

#[when(expr = "{string} comenta en la tarea {int} {string}")]
async fn comments(world: &mut NotificationsWorld, actor: String, number: u32, text: String) {
    world.comment(&actor, number, &text).await;
}

#[given(expr = "que {string} comentó {int} veces en la tarea {int}")]
async fn commented(world: &mut NotificationsWorld, actor: String, times: u32, number: u32) {
    for _ in 0..times {
        world.comment(&actor, number, "Avanzo").await;
    }
}

#[when(expr = "{string} elimina la tarea {int}")]
async fn deletes(world: &mut NotificationsWorld, actor: String, number: u32) {
    let activity = world.activity(&actor, number, What::Deleted);
    world.issue(number).deleted = true;
    world.deliver(activity).await;
}

#[when("el último evento se entrega otra vez")]
async fn delivered_again(world: &mut NotificationsWorld) {
    let activity = world.last.clone().unwrap();
    world.deliver(activity).await;
}

#[given(expr = "que {string} dejó de seguir la tarea {int}")]
async fn unwatched(world: &mut NotificationsWorld, name: String, number: u32) {
    let account = world.account(&name);
    let issue = world.issue(number).id;
    let mut watchers = world.core.watchers.lock().unwrap();
    assert!(watchers.get_mut(&issue).unwrap().remove(&account));
}

#[given(expr = "que {string} es de la organización pero no del proyecto")]
async fn only_organization(world: &mut NotificationsWorld, name: String) {
    let account = world.account(&name);
    world.core.in_organization.insert(account);
}

#[given(expr = "que {string} ya no está en el proyecto")]
async fn left_project(world: &mut NotificationsWorld, name: String) {
    let account = world.account(&name);
    assert!(world.core.in_project.remove(&account));
}

#[when(expr = "{string} marca como leído su primer aviso")]
async fn marks_first(world: &mut NotificationsWorld, name: String) {
    let first = world.items(&name).await[0].notification.id;
    world.mark(&name, &[first]).await;
}

#[when(expr = "{string} marca como leídos todos sus avisos")]
async fn marks_all(world: &mut NotificationsWorld, name: String) {
    marks_those_of(world, name.clone(), name).await;
}

#[when(expr = "{string} intenta marcar como leídos los avisos de {string}")]
async fn marks_those_of(world: &mut NotificationsWorld, name: String, owner: String) {
    let items = world.items(&owner).await;
    let ids: Vec<_> = items.iter().map(|item| item.notification.id).collect();
    assert!(!ids.is_empty());
    world.mark(&name, &ids).await;
}

#[when(expr = "pasan {int} minutos")]
async fn minutes_pass(world: &mut NotificationsWorld, minutes: u64) {
    let minutes = Duration::from_secs(minutes * 60);
    world.now = world.now.saturating_add(minutes);
}

#[when("el otro canal cuenta lo pendiente")]
async fn relayed(world: &mut NotificationsWorld) {
    let relay = world.relay().await.unwrap();
    world.notifications.relayed(&relay.taken).await.unwrap();
}

#[then(expr = "a {string} le pasan {string}")]
async fn relays(world: &mut NotificationsWorld, name: String, expected: String) {
    let relay = world.relay().await.expect("something unread");
    assert_eq!(relay.recipient, world.account(&name));
    assert_eq!(relay.organization, world.organization);
    assert!(!relay.taken.is_empty());
    let told: Vec<_> = relay.items.iter().map(told).collect();
    assert_eq!(told.join(", "), expected);
}

#[then("nada pasa a otro canal")]
async fn relays_nothing(world: &mut NotificationsWorld) {
    assert_eq!(world.relay().await, None);
}

#[then(expr = "{string} tiene el aviso {string}")]
async fn has(world: &mut NotificationsWorld, name: String, expected: String) {
    let items: Vec<_> = world.items(&name).await.iter().map(told).collect();
    assert!(items.contains(&expected), "{items:?}");
}

#[then(expr = "{string} no tiene avisos")]
async fn has_none(world: &mut NotificationsWorld, name: String) {
    // Also what is stored and would be seen later.
    let chosen = std::mem::replace(&mut world.core.chosen, true);
    let items: Vec<_> = world.items(&name).await.iter().map(told).collect();
    world.core.chosen = chosen;
    assert_eq!(items, Vec::<String>::new());
}

#[then(expr = "{string} tiene {int} avisos")]
async fn has_count(world: &mut NotificationsWorld, name: String, count: usize) {
    assert_eq!(world.items(&name).await.len(), count);
}

#[then(expr = "la campana de {string} muestra {int} sin leer")]
async fn bell_unread(world: &mut NotificationsWorld, name: String, count: usize) {
    assert!(matches!(world.view(&name).await, Ok(Bell::On(_))));
    assert_eq!(unread(&world.items(&name).await), count);
}

#[then(expr = "el primer aviso de {string} es {string}")]
async fn first_is(world: &mut NotificationsWorld, name: String, expected: String) {
    assert_eq!(told(&world.items(&name).await[0]), expected);
}

#[then(expr = "{string} no tiene campana")]
async fn no_bell(world: &mut NotificationsWorld, name: String) {
    assert_eq!(world.view(&name).await, Ok(Bell::Off));
}

#[then(expr = "{string} no puede ver la campana")]
async fn not_allowed(world: &mut NotificationsWorld, name: String) {
    assert_eq!(world.view(&name).await, Err(BellError::NotAllowed));
}

#[then(expr = "siguen la tarea {int} {string}")]
async fn followed_by(world: &mut NotificationsWorld, number: u32, names: String) {
    let expected: BTreeSet<_> = names.split(", ").map(|name| world.account(name)).collect();
    let issue = world.issue(number).id;
    assert_eq!(world.core.watchers.lock().unwrap()[&issue], expected);
}

#[then(expr = "nadie sigue la tarea {int}")]
async fn followed_by_nobody(world: &mut NotificationsWorld, number: u32) {
    let issue = world.issue(number).id;
    assert_eq!(world.core.watchers.lock().unwrap().get(&issue), None);
}

#[given(expr = "que {string} y {string} también trabajan en {string}")]
async fn work_in_another(
    world: &mut NotificationsWorld,
    first: String,
    second: String,
    _organization: String,
) {
    let people = [first, second].map(|name| world.account(&name));
    world.core.other = Some((OrganizationId::new(new_id()), people.into()));
}

#[given(expr = "que en {string} está la tarea {int} {string} creada por {string}")]
async fn issue_in_the_other(
    world: &mut NotificationsWorld,
    _organization: String,
    number: u32,
    title: String,
    actor: String,
) {
    world
        .in_the_other(async |world| world.create(&actor, number, &title, None).await)
        .await;
}

#[given(expr = "que {string} comentó {int} veces en la tarea {int} de {string}")]
async fn commented_in_the_other(
    world: &mut NotificationsWorld,
    actor: String,
    times: usize,
    number: u32,
    _organization: String,
) {
    world
        .in_the_other(async |world| {
            for _ in 0..times {
                world.comment(&actor, number, "Listo").await;
            }
        })
        .await;
}

#[given(expr = "que {string} no usa el plugin de avisos")]
async fn other_without_plugin(world: &mut NotificationsWorld, _organization: String) {
    world.core.other_without = true;
}

#[given(expr = "que {string} ya no trabaja en {string}")]
async fn left_the_other(world: &mut NotificationsWorld, name: String, _organization: String) {
    let account = world.account(&name);
    let (_, people) = world.core.other.as_mut().unwrap();
    assert!(people.remove(&account));
}

#[then(expr = "{string} tiene {int} sin leer en la suya y {int} en {string}")]
async fn unread_in_each(
    world: &mut NotificationsWorld,
    name: String,
    own: usize,
    other: usize,
    _organization: String,
) {
    let (other_id, _) = world.core.other.clone().unwrap();
    let expected = [(world.organization, own), (other_id, other)]
        .map(|(organization, unread)| UnreadIn {
            organization,
            unread,
        })
        .to_vec();
    assert_eq!(world.unread_per_organization(&name).await, expected);
}

#[then(expr = "{string} solo sabe de la suya, con {int} sin leer")]
async fn unread_only_in_own(world: &mut NotificationsWorld, name: String, unread: usize) {
    let expected = vec![UnreadIn {
        organization: world.organization,
        unread,
    }];
    assert_eq!(world.unread_per_organization(&name).await, expected);
}

fn main() {
    futures::executor::block_on(
        NotificationsWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit("tests/features"),
    );
}
