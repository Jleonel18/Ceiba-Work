//! Scenarios of the email plugin (E15-1 to E15-3).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use ceiba_email::application::ports::{Core, MailError, StorageError, Unread};
use ceiba_email::application::{
    ChangePreference, EmailSettings, Outcome, PreferenceError, SendDue, ViewEmailSettings,
};
use ceiba_email::domain::{AccountId, Message, News, OrganizationId, Preference, What};
use ceiba_email::testing::{FakeMailer, InMemoryPreferenceRepository};
use ceiba_kernel::{Clock, Id, Timestamp};
use cucumber::{World, given, then, when};

const PUBLIC_URL: &str = "https://ceiba.ejemplo.com";

fn new_id() -> Id {
    Id::new_v7(Timestamp::UNIX_EPOCH)
}

/// What the modules and the bell would answer.
#[derive(Debug, Default)]
struct FakeCore {
    chosen: bool,
    belongs: bool,
    organization_name: String,
    addresses: BTreeMap<AccountId, String>,
    unread: Mutex<Option<Unread>>,
}

impl Core for FakeCore {
    async fn is_chosen(&self, _: OrganizationId) -> Result<bool, StorageError> {
        Ok(self.chosen)
    }

    async fn belongs(&self, _: AccountId, _: OrganizationId) -> Result<bool, StorageError> {
        Ok(self.belongs)
    }

    async fn address(&self, account: AccountId) -> Result<Option<String>, StorageError> {
        Ok(self.addresses.get(&account).cloned())
    }

    async fn organization_name(&self, _: OrganizationId) -> Result<Option<String>, StorageError> {
        Ok(Some(self.organization_name.clone()))
    }

    async fn take_unread(&self) -> Result<Option<Unread>, StorageError> {
        Ok(self.unread.lock().unwrap().clone())
    }

    async fn settle(&self, taken: &[Id]) -> Result<(), StorageError> {
        let settled = self.unread.lock().unwrap().take();
        assert_eq!(settled.unwrap().taken, taken);
        Ok(())
    }
}

#[derive(Debug)]
struct SetClock(Timestamp);

impl Clock for SetClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

#[derive(Debug, World)]
#[world(init = Self::new)]
struct EmailWorld {
    core: FakeCore,
    preferences: InMemoryPreferenceRepository,
    mailer: FakeMailer,
    clock: SetClock,
    organization: OrganizationId,
    accounts: BTreeMap<String, AccountId>,
}

impl EmailWorld {
    fn new() -> Self {
        Self {
            core: FakeCore::default(),
            preferences: InMemoryPreferenceRepository::default(),
            mailer: FakeMailer::default(),
            clock: SetClock(Timestamp::from_unix_millis(1_000_000).unwrap()),
            organization: OrganizationId::new(new_id()),
            accounts: BTreeMap::new(),
        }
    }

    fn unread(&mut self, name: &str) -> &mut Unread {
        let empty = Unread {
            recipient: self.accounts[name],
            organization: self.organization,
            taken: Vec::new(),
            news: Vec::new(),
        };
        let unread = self.core.unread.get_mut().unwrap();
        unread.get_or_insert(empty)
    }

    fn happened(&mut self, name: &str, what: What, actor: &str, key: &str, title: &str) {
        let news = News {
            what,
            actor: actor.to_owned(),
            project: new_id(),
            issue: new_id(),
            issue_key: key.to_owned(),
            issue_title: title.to_owned(),
            occurred_at: self.clock.now(),
        };
        let unread = self.unread(name);
        unread.taken.push(new_id());
        unread.news.push(news);
    }

    async fn view(&self, name: &str) -> Result<EmailSettings, PreferenceError> {
        ViewEmailSettings::new(&self.preferences, &self.core)
            .execute(self.accounts[name], self.organization)
            .await
    }

    async fn change(&self, name: &str, preference: Preference) -> Result<(), PreferenceError> {
        ChangePreference::new(&self.preferences, &self.core)
            .execute(self.accounts[name], self.organization, preference)
            .await
    }

    fn last(&self) -> Message {
        self.mailer.sent().last().expect("an email").clone()
    }
}

#[given(expr = "{string} con el correo {string} en la organización {string}")]
async fn member(world: &mut EmailWorld, name: String, address: String, organization: String) {
    let account = AccountId::new(new_id());
    world.accounts.insert(name, account);
    world.core.addresses.insert(account, address);
    world.core.organization_name = organization;
    world.core.belongs = true;
}

#[given("que la organización usa el plugin de correo")]
async fn uses_plugin(world: &mut EmailWorld) {
    world.core.chosen = true;
}

#[given("que la organización deja de usar el plugin de correo")]
async fn leaves_plugin(world: &mut EmailWorld) {
    world.core.chosen = false;
}

#[given(expr = "que {string} ya no está en la organización")]
async fn left(world: &mut EmailWorld, name: String) {
    assert!(world.accounts.contains_key(&name));
    world.core.belongs = false;
}

/// «actor reason key title», with the status after a colon.
#[given(expr = "que {string} no leyó {string}")]
async fn did_not_read(world: &mut EmailWorld, name: String, told: String) {
    let parts: Vec<_> = told.splitn(4, ' ').collect();
    let &[actor, reason, key, title] = parts.as_slice() else {
        panic!("{told}");
    };
    let what = match reason.split_once(':') {
        Some(("status_changed", to)) => What::StatusChanged(to.to_owned()),
        None if reason == "assigned" => What::Assigned,
        None if reason == "mentioned" => What::Mentioned,
        None if reason == "commented" => What::Commented,
        None if reason == "attached" => What::Attached,
        _ => panic!("{reason}"),
    };
    world.happened(&name, what, actor, key, title);
}

#[given(expr = "que {string} no leyó {int} comentarios")]
async fn did_not_read_many(world: &mut EmailWorld, name: String, count: u32) {
    for _ in 0..count {
        world.happened(&name, What::Commented, "ana", "TIE-1", "Pagar");
    }
}

#[given(expr = "que {string} no leyó un aviso de la tarea {string} con otra línea {string}")]
async fn did_not_read_two_lines(
    world: &mut EmailWorld,
    name: String,
    first: String,
    second: String,
) {
    let title = format!("{first}\r\n{second}");
    world.happened(&name, What::Assigned, "ana", "TIE-1", &title);
}

#[given(expr = "que {string} ya no puede ver lo que no leyó")]
async fn may_not_see(world: &mut EmailWorld, name: String) {
    world.unread(&name).taken.push(new_id());
}

#[given("que pasa un día")]
async fn a_day_passes(world: &mut EmailWorld) {
    let day = Duration::from_secs(24 * 60 * 60);
    world.clock.0 = world.clock.0.saturating_add(day);
}

#[given("que el servidor de correo no responde")]
async fn server_down(world: &mut EmailWorld) {
    let error = MailError::Unavailable("connection refused".to_owned());
    world.mailer.fail_with(Some(error));
}

#[given("que el servidor de correo rechaza el envío")]
async fn server_refuses(world: &mut EmailWorld) {
    let error = MailError::Refused("550".to_owned());
    world.mailer.fail_with(Some(error));
}

#[when("el servidor de correo vuelve a responder")]
async fn server_back(world: &mut EmailWorld) {
    world.mailer.fail_with(None);
}

#[when("se envían los correos")]
async fn sends(world: &mut EmailWorld) {
    let send = SendDue {
        preferences: &world.preferences,
        core: &world.core,
        mailer: &world.mailer,
        clock: &world.clock,
        public_url: PUBLIC_URL,
    };
    loop {
        let outcome = send.execute().await.unwrap();
        if matches!(outcome, Outcome::Nothing | Outcome::Unavailable(_)) {
            return;
        }
    }
}

#[when(expr = "{string} deja de recibir correos")]
async fn wants_none(world: &mut EmailWorld, name: String) {
    let preference = Preference {
        wanted: false,
        ..Preference::default()
    };
    world.change(&name, preference).await.unwrap();
}

#[when(expr = "{string} elige recibir correos en {string}")]
async fn wants_in(world: &mut EmailWorld, name: String, language: String) {
    let preference = Preference {
        wanted: true,
        language: language.parse().unwrap(),
    };
    world.change(&name, preference).await.unwrap();
}

#[then("no sale ningún correo")]
async fn none_sent(world: &mut EmailWorld) {
    assert_eq!(*world.mailer.sent(), []);
}

#[then(expr = "sale {int} correo")]
async fn sent(world: &mut EmailWorld, count: usize) {
    assert_eq!(world.mailer.sent().len(), count);
}

#[then(expr = "lo que {string} no leyó sigue pendiente")]
async fn still_pending(world: &mut EmailWorld, name: String) {
    let unread = world.core.unread.lock().unwrap();
    assert_eq!(unread.as_ref().unwrap().recipient, world.accounts[&name]);
}

#[then("no queda nada pendiente")]
async fn nothing_pending(world: &mut EmailWorld) {
    assert_eq!(*world.core.unread.lock().unwrap(), None);
}

#[then(expr = "{string} recibe el asunto {string}")]
async fn gets(world: &mut EmailWorld, address: String, subject: String) {
    let last = world.last();
    assert_eq!((last.to, last.subject), (address, subject));
}

#[then(expr = "el correo dice {string}")]
async fn says(world: &mut EmailWorld, text: String) {
    let body = world.last().body;
    assert!(body.contains(&text), "{body}");
}

#[then("el correo lleva a la tarea")]
async fn leads_to_issue(world: &mut EmailWorld) {
    let body = world.last().body;
    let link = body.lines().find(|line| line.starts_with("  ")).unwrap();
    let path = link.trim().strip_prefix(PUBLIC_URL).unwrap();
    let parts: Vec<_> = path.split('/').collect();
    let &["", "projects", project, "issues", issue] = parts.as_slice() else {
        panic!("{link}");
    };
    assert!(project.parse::<Id>().is_ok() && issue.parse::<Id>().is_ok());
}

#[then("el correo dice cómo dejar de recibirlos")]
async fn says_how_to_stop(world: &mut EmailWorld) {
    let account = format!("{PUBLIC_URL}/account");
    assert!(world.last().body.contains(&account));
}

#[then(expr = "{string} recibe correos en {string} en {string}")]
async fn gets_emails(world: &mut EmailWorld, name: String, language: String, address: String) {
    let expected = EmailSettings::On {
        preference: Preference {
            wanted: true,
            language: language.parse().unwrap(),
        },
        address: Some(address),
    };
    assert_eq!(world.view(&name).await, Ok(expected));
}

#[then(expr = "{string} no tiene nada que elegir")]
async fn nothing_to_choose(world: &mut EmailWorld, name: String) {
    assert_eq!(world.view(&name).await, Ok(EmailSettings::Off));
}

#[then(expr = "{string} no puede ver sus correos")]
async fn may_not_view(world: &mut EmailWorld, name: String) {
    assert_eq!(world.view(&name).await, Err(PreferenceError::NotAllowed));
}

#[then(expr = "{string} no puede cambiar sus correos")]
async fn may_not_change(world: &mut EmailWorld, name: String) {
    let answer = world.change(&name, Preference::default()).await;
    assert!(matches!(
        answer,
        Err(PreferenceError::NotAllowed | PreferenceError::Off)
    ));
}

fn main() {
    futures::executor::block_on(
        EmailWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit("tests/features"),
    );
}
