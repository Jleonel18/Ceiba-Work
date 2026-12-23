//! Scenarios of the GitHub plugin (E12-1, E12-2, E12-3).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::Duration;

use ceiba_github::application::ports::{
    Core, GitHubError, Permission, RepositoryStore, StorageError,
};
use ceiba_github::application::{
    ConnectError, ConnectRepository, DisconnectError, DisconnectRepository, IssueGitHub,
    IssueGitHubError, LinkedItem, ListError, ListRepositories, ProjectRepositories, SyncDue,
    SyncError, SyncNow, ViewIssueGitHub,
};
use ceiba_github::domain::{
    AccountId, Branch, Checks, Commit, IssueId, LinkKind, OrganizationId, Problem, ProjectId, Pull,
    PullState, PullStatus, Repository, RepositoryName, Review,
};
use ceiba_github::testing::{FakeGitHub, FakeVault, InMemoryRepositoryStore};
use ceiba_kernel::{Clock, Id, IdGenerator, SystemClock, Timestamp, UuidV7Generator};
use cucumber::gherkin::Step;
use cucumber::{World, given, then, when};
use futures::FutureExt;

const EVERY: Duration = Duration::from_secs(5 * 60);

fn new_id() -> Id {
    UuidV7Generator::new(SystemClock).generate()
}

/// What the modules would answer.
#[derive(Debug, Default)]
struct FakeCore {
    chosen: bool,
    /// The project turned it off (E11-3).
    off: bool,
    deleted: bool,
    keys: BTreeSet<String>,
    admins: BTreeSet<AccountId>,
    members: BTreeSet<AccountId>,
    issues: Mutex<BTreeMap<u32, IssueId>>,
}

impl Core for FakeCore {
    async fn is_on(&self, _: OrganizationId, _: ProjectId) -> Result<bool, StorageError> {
        Ok(self.chosen && !self.off)
    }

    async fn may_connect(
        &self,
        account: AccountId,
        _: OrganizationId,
        _: ProjectId,
    ) -> Result<Permission, StorageError> {
        Ok(if self.admins.contains(&account) {
            Permission::Allowed
        } else if self.members.contains(&account) {
            Permission::NotAllowed
        } else {
            Permission::NotFound
        })
    }

    async fn issue_number(
        &self,
        account: AccountId,
        _: OrganizationId,
        _: ProjectId,
        issue: IssueId,
    ) -> Result<Option<u32>, StorageError> {
        let sees = self.members.contains(&account) || self.admins.contains(&account);
        let issues = self.issues.lock().unwrap();
        let found = issues.iter().find(|(_, id)| **id == issue);
        Ok(found.map(|(number, _)| *number).filter(|_| sees))
    }

    async fn project_exists(&self, _: OrganizationId, _: ProjectId) -> Result<bool, StorageError> {
        Ok(!self.deleted)
    }

    async fn is_key_of(
        &self,
        _: OrganizationId,
        _: ProjectId,
        key: &str,
    ) -> Result<bool, StorageError> {
        Ok(self.keys.contains(key))
    }
}

#[derive(Debug, Clone, Copy)]
struct SetClock(Timestamp);

impl Clock for SetClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// Why something was refused, whatever it was.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Refusal {
    Connect(ConnectError),
    Sync(SyncError),
    NotAllowed,
}

#[derive(Debug, World)]
#[world(init = Self::new)]
struct GitHubWorld {
    core: FakeCore,
    github: FakeGitHub,
    vault: FakeVault,
    repositories: InMemoryRepositoryStore,
    clock: SetClock,
    ids: UuidV7Generator<SystemClock>,
    organization: OrganizationId,
    project: ProjectId,
    accounts: BTreeMap<String, AccountId>,
    refusal: Option<Refusal>,
}

impl GitHubWorld {
    fn new() -> Self {
        Self {
            core: FakeCore::default(),
            github: FakeGitHub::default(),
            vault: FakeVault {
                key: Some("key".to_owned()),
            },
            repositories: InMemoryRepositoryStore::default(),
            clock: SetClock(Timestamp::from_unix_millis(1_700_000_000_000).unwrap()),
            ids: UuidV7Generator::new(SystemClock),
            organization: OrganizationId::new(new_id()),
            project: ProjectId::new(new_id()),
            accounts: BTreeMap::new(),
            refusal: None,
        }
    }

    fn account(&mut self, name: &str) -> AccountId {
        let new = || AccountId::new(new_id());
        *self.accounts.entry(name.to_owned()).or_insert_with(new)
    }

    async fn connect(&mut self, name: &str, repository: &str, token: &str) {
        let actor = self.account(name);
        let answer = ConnectRepository {
            repositories: &self.repositories,
            core: &self.core,
            github: &self.github,
            vault: &self.vault,
            clock: &self.clock,
            ids: &self.ids,
        }
        .execute(actor, self.organization, self.project, repository, token)
        .await;
        self.refusal = answer.err().map(Refusal::Connect);
    }

    async fn connected(&self) -> Vec<Repository> {
        self.repositories.of_project(self.project).await.unwrap()
    }

    async fn repository(&self, name: &str) -> Repository {
        let connected = self.connected().await;
        let name = RepositoryName::parse(name).unwrap();
        connected
            .into_iter()
            .find(|known| known.name == name)
            .unwrap()
    }

    fn due(
        &self,
    ) -> SyncDue<'_, InMemoryRepositoryStore, FakeCore, FakeGitHub, FakeVault, SetClock> {
        SyncDue {
            repositories: &self.repositories,
            core: &self.core,
            github: &self.github,
            vault: &self.vault,
            clock: &self.clock,
            every: EVERY,
        }
    }

    async fn pass(&self) {
        while self.due().next().await.unwrap().is_some() {}
    }

    fn wait(&mut self, minutes: u64) {
        self.clock.0 = self
            .clock
            .0
            .saturating_add(Duration::from_secs(60 * minutes));
    }

    async fn see(&mut self, name: &str, number: u32) -> Result<IssueGitHub, IssueGitHubError> {
        let actor = self.account(name);
        let issue = *self
            .core
            .issues
            .lock()
            .unwrap()
            .entry(number)
            .or_insert_with(|| IssueId::new(new_id()));
        ViewIssueGitHub {
            repositories: &self.repositories,
            core: &self.core,
        }
        .execute(actor, self.organization, self.project, issue)
        .await
    }

    async fn items(&mut self, name: &str, number: u32) -> Vec<LinkedItem> {
        match self.see(name, number).await.unwrap() {
            IssueGitHub::On(items) => items,
            IssueGitHub::Off => Vec::new(),
        }
    }

    fn commit(&self, message: &str) -> Commit {
        let sha = new_id().to_string();
        Commit {
            url: format!("https://github.com/acme/Tienda/commit/{sha}"),
            sha,
            message: message.to_owned(),
            author: Some("luis".to_owned()),
            committed_at: self.clock.0,
        }
    }

    fn open(&self, number: u32, title: &str, branch: &str) {
        let pull = Pull {
            number,
            title: title.to_owned(),
            branch: branch.to_owned(),
            url: format!("https://github.com/acme/Tienda/pull/{number}"),
            author: Some("luis".to_owned()),
            updated_at: self.clock.0,
            status: PullStatus {
                state: PullState::Open,
                checks: None,
                review: None,
            },
            commits: Vec::new(),
        };
        self.github.change(|activity| activity.pulls.push(pull));
    }

    fn change(&self, number: u32, change: impl FnOnce(&mut Pull)) {
        self.github.change(|activity| {
            let mut pulls = activity.pulls.iter_mut();
            change(pulls.find(|pull| pull.number == number).unwrap());
        });
    }
}

#[given(expr = "que la organización usa el plugin de GitHub")]
fn chosen(world: &mut GitHubWorld) {
    world.core.chosen = true;
    world.github.change(|activity| activity.all_branches = true);
}

#[given(expr = "que la organización deja de usar el plugin de GitHub")]
#[when(expr = "la organización deja de usar el plugin de GitHub")]
fn not_chosen(world: &mut GitHubWorld) {
    world.core.chosen = false;
}

#[when("el proyecto apaga el plugin de GitHub")]
fn turned_off(world: &mut GitHubWorld) {
    world.core.off = true;
}

#[when("el proyecto vuelve a encender el plugin de GitHub")]
fn turned_on(world: &mut GitHubWorld) {
    world.core.off = false;
}

#[then(expr = "{string} ve que sigue conectado {string} con GitHub apagado")]
async fn sees_what_was_left(world: &mut GitHubWorld, name: String, repository: String) {
    let actor = world.account(&name);
    let answer = ListRepositories {
        repositories: &world.repositories,
        core: &world.core,
        vault: &world.vault,
    }
    .execute(actor, world.organization, world.project)
    .await;
    let Ok(ProjectRepositories::Off { repositories }) = answer else {
        panic!("{answer:?}");
    };
    let names: Vec<_> = repositories
        .iter()
        .map(|one| one.name.to_string())
        .collect();
    assert_eq!(names, [repository]);
}

#[given(expr = "que {string} es admin del proyecto {string}")]
fn is_admin(world: &mut GitHubWorld, name: String, key: String) {
    let account = world.account(&name);
    world.core.admins.insert(account);
    world.core.keys.insert(key);
}

#[given(expr = "que {string} es miembro del proyecto {string}")]
fn is_member(world: &mut GitHubWorld, name: String, _key: String) {
    let account = world.account(&name);
    world.core.members.insert(account);
}

#[given(expr = "que en GitHub existe el repositorio {string}, que abre el token {string}")]
fn exists(world: &mut GitHubWorld, name: String, token: String) {
    world.github.has(RepositoryName::parse(&name));
    world.github.accepts(&token);
}

#[given(expr = "que en GitHub el token {string} también abre {string}")]
fn also_opens(world: &mut GitHubWorld, token: String, _name: String) {
    world.github.accepts(&token);
}

#[given(expr = "que {string} conectó {string} con el token {string}")]
async fn was_connected(world: &mut GitHubWorld, name: String, repository: String, token: String) {
    world.connect(&name, &repository, &token).await;
    assert_eq!(world.refusal, None);
}

#[when(expr = "{string} conecta {string} con el token {string}")]
async fn connects(world: &mut GitHubWorld, name: String, repository: String, token: String) {
    world.connect(&name, &repository, &token).await;
}

#[given(expr = "que el proyecto ya tiene {int} repositorios conectados")]
async fn already_has(world: &mut GitHubWorld, count: usize) {
    let (project, admin) = (world.project, *world.core.admins.first().unwrap());
    let name = |number| RepositoryName::parse(&format!("acme/{number}")).unwrap();
    let real = RepositoryName::parse("acme/Tienda");
    world.github.accepts("gh-otro");
    for number in 0..count {
        world.github.has(Some(name(number)));
        let connect = ConnectRepository {
            repositories: &world.repositories,
            core: &world.core,
            github: &world.github,
            vault: &world.vault,
            clock: &world.clock,
            ids: &world.ids,
        };
        let name = name(number).to_string();
        connect
            .execute(admin, world.organization, project, &name, "gh-otro")
            .await
            .unwrap();
    }
    world.github.has(real);
}

#[given(expr = "que la instalación no tiene clave para cifrar")]
fn no_key(world: &mut GitHubWorld) {
    world.vault.key = None;
}

#[when(expr = "la instalación cambia su clave")]
fn another_key(world: &mut GitHubWorld) {
    world.vault.key = Some("another".to_owned());
}

#[given(expr = "que GitHub no contesta")]
#[when(expr = "GitHub deja de contestar")]
fn does_not_answer(world: &mut GitHubWorld) {
    let failure = GitHubError::Unreachable("timeout".to_owned());
    world.github.fails(Some(failure));
}

#[when(expr = "GitHub vuelve a contestar")]
fn answers_again(world: &mut GitHubWorld) {
    world.github.fails(None);
}

#[when(expr = "GitHub pide ir más despacio")]
fn slow_down(world: &mut GitHubWorld) {
    world.github.fails(Some(GitHubError::RateLimited));
}

#[when(expr = "en GitHub se revoca el token")]
fn revoked(world: &mut GitHubWorld) {
    world.github.revokes_every_token();
}

#[when(expr = "en GitHub se borra el repositorio")]
fn deleted_there(world: &mut GitHubWorld) {
    world.github.has(None);
}

#[when(expr = "{string} desconecta {string}")]
async fn disconnects(world: &mut GitHubWorld, name: String, repository: String) {
    let actor = world.account(&name);
    let id = world.repository(&repository).await.id;
    let answer = DisconnectRepository {
        repositories: &world.repositories,
        core: &world.core,
        clock: &world.clock,
        ids: &world.ids,
    }
    .execute(actor, world.organization, world.project, id)
    .await;
    world.refusal = match answer {
        Ok(()) => None,
        Err(DisconnectError::NotAllowed) => Some(Refusal::NotAllowed),
        Err(other) => panic!("{other:?}"),
    };
}

#[when(expr = "{string} mira los repositorios del proyecto")]
async fn lists(world: &mut GitHubWorld, name: String) {
    let actor = world.account(&name);
    let answer = ListRepositories {
        repositories: &world.repositories,
        core: &world.core,
        vault: &world.vault,
    }
    .execute(actor, world.organization, world.project)
    .await;
    world.refusal = match answer {
        Ok(ProjectRepositories::On { .. } | ProjectRepositories::Off { .. }) => None,
        Err(ListError::NotAllowed) => Some(Refusal::NotAllowed),
        Err(other) => panic!("{other:?}"),
    };
}

#[given(expr = "que {string} lo desconecta mientras GitHub contesta")]
async fn disconnects_meanwhile(world: &mut GitHubWorld, _name: String) {
    let store = world.repositories.clone();
    let id = world.connected().await[0].id;
    world.github.meanwhile(move || {
        store.forget(id).now_or_never().unwrap().unwrap();
    });
}

#[given(expr = "que el proyecto se borra")]
fn project_deleted(world: &mut GitHubWorld) {
    world.core.deleted = true;
}

#[given(expr = "que el proyecto tuvo antes la clave {string}")]
fn had_key(world: &mut GitHubWorld, key: String) {
    world.core.keys.insert(key);
}

#[given(expr = "que en GitHub hay una rama {string}")]
fn has_branch(world: &mut GitHubWorld, name: String) {
    let branch = Branch {
        url: format!("https://github.com/acme/Tienda/tree/{name}"),
        name,
        commits: vec![world.commit("sin clave")],
    };
    world
        .github
        .change(|activity| activity.branches.push(branch));
}

#[when(expr = "en GitHub se borra la rama {string}")]
fn branch_deleted(world: &mut GitHubWorld, name: String) {
    world
        .github
        .change(|activity| activity.branches.retain(|branch| branch.name != name));
}

#[given(expr = "que en GitHub hay un commit {string} en la rama principal")]
fn has_commit(world: &mut GitHubWorld, message: String) {
    let commit = world.commit(&message);
    world
        .github
        .change(|activity| activity.commits.push(commit));
}

#[given(expr = "que en GitHub hay un PR {int} {string} abierto")]
fn has_pull(world: &mut GitHubWorld, number: u32, title: String) {
    world.open(number, &title, "pagar");
}

#[given(expr = "que en GitHub hay un PR {int} {string} abierto desde la rama {string}")]
fn has_pull_from(world: &mut GitHubWorld, number: u32, title: String, branch: String) {
    world.open(number, &title, &branch);
}

#[given(expr = "que el PR {int} tiene un commit {string}")]
fn pull_commit(world: &mut GitHubWorld, number: u32, message: String) {
    let commit = world.commit(&message);
    world.change(number, |pull| pull.commits.push(commit));
}

#[given(expr = "que el PR {int} tiene las comprobaciones {string} y la revisión {string}")]
fn pull_status(world: &mut GitHubWorld, number: u32, checks: String, review: String) {
    world.change(number, |pull| {
        pull.status.checks = Some(Checks::from_id(&checks).unwrap());
        pull.status.review = Some(Review::from_id(&review).unwrap());
    });
}

#[when(expr = "el PR {int} se fusiona")]
fn pull_merged(world: &mut GitHubWorld, number: u32) {
    world.change(number, |pull| pull.status.state = PullState::Merged);
}

#[when(expr = "en GitHub el PR {int} pasa a llamarse {string}")]
fn pull_renamed(world: &mut GitHubWorld, number: u32, title: String) {
    world.change(number, |pull| pull.title = title);
}

/// Whenever it is, the next time to ask comes.
#[when(expr = "se sincroniza")]
async fn synced(world: &mut GitHubWorld) {
    world.wait(24 * 60);
    world.pass().await;
}

#[when(expr = "pasa el sistema")]
async fn passes(world: &mut GitHubWorld) {
    world.pass().await;
}

#[when(expr = "pasa el sistema en dos servidores a la vez")]
async fn passes_twice(world: &mut GitHubWorld) {
    futures::join!(world.pass(), world.pass());
}

#[when(expr = "pasan {int} minutos")]
fn time_passes(world: &mut GitHubWorld, minutes: u64) {
    world.wait(minutes);
}

#[when(expr = "{string} pide sincronizar {string}")]
async fn asks_to_sync(world: &mut GitHubWorld, name: String, repository: String) {
    let actor = world.account(&name);
    let id = world.repository(&repository).await.id;
    let synced = SyncNow(world.due())
        .execute(actor, world.organization, world.project, id)
        .await
        .unwrap();
    assert_eq!(synced.synced_at, Some(world.clock.0));
}

#[when(expr = "{string} intenta sincronizar {string}")]
async fn tries_to_sync(world: &mut GitHubWorld, name: String, repository: String) {
    let actor = world.account(&name);
    let id = world.repository(&repository).await.id;
    let answer = SyncNow(world.due())
        .execute(actor, world.organization, world.project, id)
        .await;
    world.refusal = answer.err().map(Refusal::Sync);
}

#[then(expr = "el proyecto tiene conectado {string}")]
async fn has_connected(world: &mut GitHubWorld, name: String) {
    assert_eq!(world.refusal, None);
    let connected = world.connected().await;
    let names: Vec<_> = connected
        .iter()
        .map(|known| known.name.to_string())
        .collect();
    assert_eq!(names, [name]);
}

#[then(expr = "el proyecto no tiene repositorios conectados")]
async fn has_nothing_connected(world: &mut GitHubWorld) {
    assert_eq!(world.connected().await, []);
}

#[then(expr = "no queda guardado ningún repositorio")]
fn nothing_stored(world: &mut GitHubWorld) {
    assert!(world.repositories.is_empty());
}

#[then(expr = "queda anotado que {string} lo conectó")]
fn connected_event(world: &mut GitHubWorld, name: String) {
    let account = world.account(&name);
    let [event] = &world.repositories.connected()[..] else {
        panic!("one event");
    };
    assert_eq!(event.account_id, account);
}

#[then(expr = "queda anotado que {string} lo desconectó")]
fn disconnected_event(world: &mut GitHubWorld, name: String) {
    let account = world.account(&name);
    let [event] = &world.repositories.disconnected()[..] else {
        panic!("one event");
    };
    assert_eq!(event.account_id, account);
}

#[then(expr = "el token se guarda cifrado")]
async fn token_sealed(world: &mut GitHubWorld) {
    let connected = world.connected().await;
    assert!(!connected[0].token.as_str().contains("gh-bueno"));
}

#[then(expr = "se usa el token {string}")]
async fn token_used(world: &mut GitHubWorld, token: String) {
    world.pass().await;
    assert_eq!(world.github.asked(), [token]);
}

#[then(expr = "no se preguntó nada a GitHub")]
fn nothing_asked(world: &mut GitHubWorld) {
    assert_eq!(world.github.times_found(), 0);
}

#[then(expr = "GitHub recibió {int} consulta(s)")]
fn times_asked(world: &mut GitHubWorld, times: usize) {
    assert_eq!(world.github.asked().len(), times);
}

#[then(regex = r"^se rechaza porque (.+)$")]
fn refused(world: &mut GitHubWorld, reason: String) {
    use ConnectError as E;
    use Refusal::Connect;
    let refusal = world.refusal.take().unwrap();
    let expected = match reason.as_str() {
        "no tiene permiso" => {
            assert!(matches!(
                refusal,
                Refusal::NotAllowed | Connect(E::NotAllowed)
            ));
            return;
        }
        "GitHub no contesta" => {
            assert!(matches!(
                refusal,
                Connect(E::GitHub(GitHubError::Unreachable(_)))
            ));
            return;
        }
        "el proyecto no usa el plugin" => {
            assert_eq!(refusal, Refusal::Sync(SyncError::PluginOff));
            return;
        }
        "el nombre no es de un repositorio" => E::InvalidName,
        "el token no es válido" => E::InvalidToken,
        "GitHub no acepta el token" => E::GitHub(GitHubError::TokenRefused),
        "ese repositorio no se encuentra" => E::GitHub(GitHubError::RepositoryNotFound),
        "el proyecto ya tiene demasiados" => E::TooMany,
        "no hay dónde guardar el token" => E::NoKey,
        "el proyecto no existe" => E::ProjectNotFound,
        "la organización no usa el plugin" => E::PluginOff,
        other => panic!("{other}"),
    };
    assert_eq!(refusal, Connect(expected));
}

#[then(expr = "{string} ve en la tarea {int}:")]
async fn sees_all(world: &mut GitHubWorld, name: String, number: u32, step: &Step) {
    let expected: Vec<_> = step.table.as_ref().unwrap().rows[1..].to_vec();
    let items = world.items(&name, number).await;
    let seen: Vec<_> = items
        .iter()
        .map(|item| {
            let kind = match item.link.kind {
                LinkKind::Pull(_) => "PR",
                LinkKind::Branch => "rama",
                LinkKind::Commit => "commit",
            };
            vec![kind.to_owned(), item.link.title.clone()]
        })
        .collect();
    assert_eq!(seen, expected);
}

#[then(
    expr = "{string} ve el PR {int} en la tarea {int} {string} con las comprobaciones {string} y la revisión {string}"
)]
async fn sees_pull(
    world: &mut GitHubWorld,
    name: String,
    pull: u32,
    number: u32,
    state: String,
    checks: String,
    review: String,
) {
    let items = world.items(&name, number).await;
    let expected = LinkKind::Pull(PullStatus {
        state: PullState::from_id(&state).unwrap(),
        checks: Checks::from_id(&checks),
        review: Review::from_id(&review),
    });
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].link.external_id, pull.to_string());
    assert_eq!(items[0].link.kind, expected);
}

#[then(regex = r#"^"([^"]+)" (ve|no ve) algo en la tarea (\d+)$"#)]
async fn sees_something(world: &mut GitHubWorld, name: String, sees: String, number: u32) {
    let items = world.items(&name, number).await;
    assert_eq!(!items.is_empty(), sees == "ve", "{items:?}");
}

#[then(expr = "{string} no ve nada de GitHub en la tarea {int}")]
async fn sees_no_section(world: &mut GitHubWorld, name: String, number: u32) {
    assert_eq!(world.see(&name, number).await, Ok(IssueGitHub::Off));
}

#[then(expr = "para {string} la tarea {int} no existe")]
async fn no_issue(world: &mut GitHubWorld, name: String, number: u32) {
    let seen = world.see(&name, number).await;
    assert_eq!(seen, Err(IssueGitHubError::IssueNotFound));
}

#[then(expr = "{string} tiene el problema {string}")]
async fn has_problem(world: &mut GitHubWorld, name: String, problem: String) {
    let found = world.repository(&name).await.problem;
    assert_eq!(found, Some(Problem::from_id(&problem).unwrap()));
}

#[then(expr = "{string} no tiene problemas")]
async fn has_no_problem(world: &mut GitHubWorld, name: String) {
    assert_eq!(world.repository(&name).await.problem, None);
}

fn main() {
    futures::executor::block_on(
        GitHubWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit("tests/features"),
    );
}
