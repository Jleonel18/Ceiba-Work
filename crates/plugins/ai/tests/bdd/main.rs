//! Scenarios of the AI plugin (E14-1, E14-2, E14-3, E14-4, E14-8).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use ceiba_ai::application::ports::{
    ConnectionStore, Core, ProjectError, Prompt, ProviderError, Standing, StorageError,
};
use ceiba_ai::application::{
    AiView, Answer, AskAboutProject, AskError, ConnectAi, ConnectError, DisconnectAi,
    DisconnectError, MAX_BRIEF_LENGTH, ViewAi, ViewError,
};
use ceiba_ai::domain::{
    AccountId, Comment, ConversationViolation, Idea, IdeaKind, Issue, Model, ModelTier,
    OrganizationId, Project, ProjectId, Provider, Reply, Turn,
};
use ceiba_ai::testing::{FakeKeyVault, FakeProvider, InMemoryConnectionStore};
use ceiba_kernel::{Id, IdGenerator, SystemClock, UuidV7Generator};
use cucumber::gherkin::Step;
use cucumber::{World, given, then, when};

/// Of Claude, unless a scenario says another.
fn claude(tier: &str) -> Model {
    model("claude", tier)
}

fn model(provider: &str, tier: &str) -> Model {
    Model {
        provider: Provider::from_id(provider).unwrap(),
        tier: ModelTier::from_id(tier).unwrap(),
    }
}

fn new_id() -> Id {
    UuidV7Generator::new(SystemClock).generate()
}

/// What the modules would answer.
#[derive(Debug, Default)]
struct FakeCore {
    chosen: bool,
    /// The project turned it off (E11-3).
    off: bool,
    standings: BTreeMap<AccountId, Standing>,
    project: Option<Project>,
    viewers: Vec<AccountId>,
    comments: BTreeMap<Id, Vec<Comment>>,
    former_key: Option<String>,
    preparing: bool,
}

impl Core for FakeCore {
    async fn is_chosen(&self, _: OrganizationId) -> Result<bool, StorageError> {
        Ok(self.chosen)
    }

    async fn is_on(&self, _: OrganizationId, _: ProjectId) -> Result<bool, StorageError> {
        Ok(self.chosen && !self.off)
    }

    async fn sees(
        &self,
        account: AccountId,
        _: OrganizationId,
        _: ProjectId,
    ) -> Result<bool, StorageError> {
        Ok(self.viewers.contains(&account))
    }

    async fn standing(
        &self,
        account: AccountId,
        _: OrganizationId,
    ) -> Result<Standing, StorageError> {
        Ok(self
            .standings
            .get(&account)
            .copied()
            .unwrap_or(Standing::None))
    }

    async fn project(
        &self,
        account: AccountId,
        _: OrganizationId,
        _: ProjectId,
    ) -> Result<Option<Project>, ProjectError> {
        if self.preparing {
            return Err(ProjectError::NotPrepared);
        }
        let sees = self.viewers.contains(&account);
        Ok(self.project.clone().filter(|_| sees))
    }

    async fn is_key_of(
        &self,
        _: OrganizationId,
        _: ProjectId,
        key: &str,
    ) -> Result<bool, StorageError> {
        Ok(self.former_key.as_deref() == Some(key))
    }

    async fn comments(
        &self,
        _: AccountId,
        _: OrganizationId,
        _: ProjectId,
        issue: Id,
    ) -> Result<Vec<Comment>, StorageError> {
        Ok(self.comments.get(&issue).cloned().unwrap_or_default())
    }
}

/// Why the last thing was refused, in the words of the scenarios.
type Refusal = &'static str;

fn provider_refusal(error: &ProviderError) -> Refusal {
    match error {
        ProviderError::KeyRefused => "el proveedor no la acepta",
        ProviderError::NoCredit => "la cuenta no tiene saldo",
        ProviderError::RateLimited => "hay demasiadas preguntas",
        ProviderError::Declined => "el modelo no quiso contestar",
        ProviderError::Rejected(_) => "el proveedor no lo admite",
        ProviderError::AnswerTooLong => "la respuesta era muy larga",
        ProviderError::NotDownloaded => "falta su programa",
        ProviderError::Unavailable(_) => "el proveedor no contesta",
    }
}

#[derive(Debug, World)]
#[world(init = Self::new)]
struct AiWorld {
    core: FakeCore,
    provider: FakeProvider,
    vault: FakeKeyVault,
    connections: InMemoryConnectionStore,
    ids: UuidV7Generator<SystemClock>,
    organization: OrganizationId,
    project: ProjectId,
    accounts: BTreeMap<String, AccountId>,
    said: Vec<Turn>,
    refusal: Option<Refusal>,
    answer: Option<Answer>,
}

impl AiWorld {
    fn new() -> Self {
        Self {
            core: FakeCore::default(),
            provider: FakeProvider::default(),
            vault: FakeKeyVault {
                key: Some("key".to_owned()),
            },
            connections: InMemoryConnectionStore::default(),
            ids: UuidV7Generator::new(SystemClock),
            organization: OrganizationId::new(new_id()),
            project: ProjectId::new(new_id()),
            accounts: BTreeMap::new(),
            said: Vec::new(),
            refusal: None,
            answer: None,
        }
    }

    fn account(&mut self, name: &str) -> AccountId {
        let new = || AccountId::new(new_id());
        *self.accounts.entry(name.to_owned()).or_insert_with(new)
    }

    async fn connect(&mut self, name: &str, key: Option<&str>, model: Model) {
        let actor = self.account(name);
        let answer = ConnectAi {
            connections: &self.connections,
            core: &self.core,
            provider: &self.provider,
            vault: &self.vault,
            clock: &SystemClock,
            ids: &self.ids,
        }
        .execute(actor, self.organization, key, model)
        .await;
        self.refusal = answer.err().map(|error| match error {
            ConnectError::NotAllowed => "no está permitido",
            ConnectError::PluginOff => "el plugin no está",
            ConnectError::InvalidKey => "la clave no es válida",
            ConnectError::NoVaultKey => "la instalación no tiene clave",
            ConnectError::KeyUnreadable => "la clave guardada no se puede leer",
            ConnectError::Provider(error) => provider_refusal(&error),
            ConnectError::Storage(error) => panic!("{error:?}"),
        });
    }

    async fn disconnect(&mut self, name: &str) {
        let actor = self.account(name);
        let answer = DisconnectAi {
            connections: &self.connections,
            core: &self.core,
            clock: &SystemClock,
            ids: &self.ids,
        }
        .execute(actor, self.organization)
        .await;
        self.refusal = answer.err().map(|error| match error {
            DisconnectError::NotAllowed => "no está permitido",
            DisconnectError::Storage(error) => panic!("{error:?}"),
        });
    }

    async fn view(&mut self, name: &str) -> Result<AiView, ViewError> {
        let actor = self.account(name);
        ViewAi {
            connections: &self.connections,
            core: &self.core,
            vault: &self.vault,
        }
        .execute(actor, self.organization)
        .await
    }

    async fn view_in_project(&mut self, name: &str) -> Result<AiView, ViewError> {
        let actor = self.account(name);
        ViewAi {
            connections: &self.connections,
            core: &self.core,
            vault: &self.vault,
        }
        .in_project(actor, self.organization, self.project)
        .await
    }

    async fn ask(&mut self, name: &str, question: &str) {
        let actor = self.account(name);
        let mut turns = self.said.clone();
        turns.push(Turn::Person(question.to_owned()));
        let answer = AskAboutProject {
            connections: &self.connections,
            core: &self.core,
            provider: &self.provider,
            vault: &self.vault,
            clock: &SystemClock,
        }
        .execute(actor, self.organization, self.project, turns)
        .await;
        match answer {
            Ok(answer) => self.answer = Some(answer),
            Err(error) => {
                self.refusal = Some(match error {
                    AskError::ProjectNotFound => "el proyecto no existe",
                    AskError::PluginOff => "el plugin no está",
                    AskError::NotPrepared => "el proyecto se está preparando",
                    AskError::NotConnected => "la IA no está conectada",
                    AskError::KeyUnreadable => "la clave guardada no se puede leer",
                    AskError::Conversation(ConversationViolation::Empty) => {
                        "la pregunta está vacía"
                    }
                    AskError::Conversation(ConversationViolation::TooLong) => {
                        "la pregunta es muy larga"
                    }
                    AskError::Conversation(ConversationViolation::OutOfOrder) => {
                        "la conversación no tiene orden"
                    }
                    AskError::Provider(error) => provider_refusal(&error),
                    AskError::Storage(error) => panic!("{error:?}"),
                });
            }
        }
    }

    fn prompt(&self) -> Prompt {
        self.provider.asked().pop().expect("a question").2
    }

    /// Everything the model read about the project.
    fn read(&self) -> String {
        let prompt = self.prompt();
        prompt.project + &prompt.details
    }

    fn issue(&self, number: u32) -> Id {
        let project = self.core.project.as_ref().unwrap();
        let mut issues = project.issues.iter();
        issues.find(|issue| issue.number == number).unwrap().id
    }

    fn put_issue(&mut self, number: u32, title: &str, done: bool) -> &mut Issue {
        let issue = Issue {
            id: new_id(),
            number,
            issue_type: "task",
            title: title.to_owned(),
            description: None,
            status: "Hecho".to_owned(),
            done,
            parent: None,
            assignee: None,
            priority: None,
            points: None,
            labels: Vec::new(),
            start_date: None,
            due_date: None,
            sprint: None,
            blocked_by: Vec::new(),
            updated_at: "2026-12-22T10:00:00Z".to_owned(),
        };
        let issues = &mut self.core.project.as_mut().unwrap().issues;
        issues.push(issue);
        issues.last_mut().unwrap()
    }
}

#[given("que la organización usa el plugin de IA")]
fn chosen(world: &mut AiWorld) {
    world.core.chosen = true;
}

#[given("que la organización deja de usar el plugin de IA")]
fn not_chosen(world: &mut AiWorld) {
    world.core.chosen = false;
}

#[given("que el proyecto tiene apagada la IA")]
fn turned_off(world: &mut AiWorld) {
    world.core.off = true;
}

#[then(expr = "{string} ve la IA apagada en el proyecto")]
async fn sees_it_off(world: &mut AiWorld, name: String) {
    assert_eq!(world.view_in_project(&name).await, Ok(AiView::Off));
}

#[then(expr = "{string} ve la IA en el proyecto con el modelo {string}")]
async fn sees_it_in_project(world: &mut AiWorld, name: String, model: String) {
    let expected = AiView::On {
        model: Some(claude(&model)),
        may_configure: false,
        can_connect: true,
    };
    assert_eq!(world.view_in_project(&name).await, Ok(expected));
}

#[then(expr = "{string} no ve la IA del proyecto, porque no es suyo")]
async fn sees_no_project(world: &mut AiWorld, name: String) {
    let seen = world.view_in_project(&name).await;
    assert_eq!(seen, Err(ViewError::ProjectNotFound));
}

#[given(expr = "que {string} es {string} de la organización")]
fn belongs(world: &mut AiWorld, name: String, role: String) {
    let account = world.account(&name);
    let standing = match role.as_str() {
        "dueña" => Standing::Configures,
        "miembro" => Standing::Uses,
        other => panic!("unknown role {other}"),
    };
    world.core.standings.insert(account, standing);
}

#[given(expr = "que el proveedor acepta la clave {string}")]
fn accepts(world: &mut AiWorld, key: String) {
    world.provider.accepts(&key);
}

#[given("que el proveedor no contesta")]
fn does_not_answer(world: &mut AiWorld) {
    let failure = ProviderError::Unavailable("timeout".to_owned());
    world.provider.fails(Some(failure));
}

#[given(expr = "que el proveedor falla con {string}")]
fn provider_fails(world: &mut AiWorld, failure: String) {
    world.provider.fails(Some(match failure.as_str() {
        "clave" => ProviderError::KeyRefused,
        "saldo" => ProviderError::NoCredit,
        "límite" => ProviderError::RateLimited,
        "negativa" => ProviderError::Declined,
        "rechazo" => ProviderError::Rejected("status 400".to_owned()),
        "corte" => ProviderError::AnswerTooLong,
        "sin red" => ProviderError::Unavailable("timeout".to_owned()),
        other => panic!("unknown failure {other}"),
    }));
}

#[given("que la instalación no tiene clave para cifrar")]
fn no_vault_key(world: &mut AiWorld) {
    world.vault.key = None;
}

#[given("que la instalación cambió de clave para cifrar")]
fn other_vault_key(world: &mut AiWorld) {
    world.vault.key = Some("other".to_owned());
}

#[given(expr = "que {string} conectó la IA con la clave {string} y el modelo {string}")]
async fn was_connected(world: &mut AiWorld, name: String, key: String, model: String) {
    world.connect(&name, Some(&key), claude(&model)).await;
    assert_eq!(world.refusal, None);
}

#[given(expr = "que {string} desconectó la IA")]
async fn was_disconnected(world: &mut AiWorld, name: String) {
    world.disconnect(&name).await;
    assert_eq!(world.refusal, None);
}

#[when(expr = "{string} conecta la IA con la clave {string} y el modelo {string}")]
async fn connects(world: &mut AiWorld, name: String, key: String, model: String) {
    world.connect(&name, Some(&key), claude(&model)).await;
}

#[when(expr = "{string} cambia el modelo a {string}")]
async fn changes_model(world: &mut AiWorld, name: String, model: String) {
    world.connect(&name, None, claude(&model)).await;
}

#[when(expr = "{string} desconecta la IA")]
async fn disconnects(world: &mut AiWorld, name: String) {
    world.disconnect(&name).await;
}

#[when(expr = "{string} mira la conexión de la IA")]
async fn looks(world: &mut AiWorld, name: String) {
    world.refusal = match world.view(&name).await {
        Ok(_) => None,
        Err(ViewError::NotAllowed) => Some("no está permitido"),
        Err(error) => panic!("{error:?}"),
    };
}

#[then(expr = "la IA queda conectada con el modelo {string}")]
async fn is_connected(world: &mut AiWorld, model: String) {
    let seen = world.view("ana").await.unwrap();
    let expected = AiView::On {
        model: Some(claude(&model)),
        may_configure: true,
        can_connect: true,
    };
    assert_eq!(seen, expected);
}

#[then("la IA no está conectada")]
async fn is_not_connected(world: &mut AiWorld) {
    let stored = world.connections.find(world.organization).await.unwrap();
    assert_eq!(stored, None);
}

#[then(expr = "la clave {string} no se guarda a la vista")]
async fn key_is_sealed(world: &mut AiWorld, key: String) {
    let stored = world.connections.find(world.organization).await.unwrap();
    let stored = stored.unwrap();
    assert!(!stored.key.as_str().contains(&key));
    assert!(!format!("{stored:?}").contains(stored.key.as_str()));
}

#[then(expr = "se emite el evento {string}")]
fn emitted(world: &mut AiWorld, name: String) {
    assert_eq!(world.refusal, None);
    assert_eq!(world.connections.events().last(), Some(&name.as_str()));
}

#[then(expr = "la conexión se rechaza porque {string}")]
#[then(expr = "la desconexión se rechaza porque {string}")]
#[then(expr = "la consulta se rechaza porque {string}")]
#[then(expr = "la pregunta se rechaza porque {string}")]
fn refused(world: &mut AiWorld, reason: String) {
    assert_eq!(world.refusal, Some(reason.as_str()));
    assert_eq!(world.answer, None);
}

#[given(expr = "que {string} ve el proyecto {string} · {string}")]
fn sees_project(world: &mut AiWorld, name: String, key: String, title: String) {
    let account = world.account(&name);
    world.core.viewers.push(account);
    world.core.project = Some(Project {
        key,
        name: title,
        statuses: vec!["Por hacer".to_owned(), "Hecho".to_owned()],
        members: vec![name],
        sprints: Vec::new(),
        issues: Vec::new(),
    });
}

#[given(expr = "que a la tarea {int} la bloquea la tarea {int}")]
fn is_blocked(world: &mut AiWorld, number: u32, blocker: u32) {
    let issues = &mut world.core.project.as_mut().unwrap().issues;
    let issue = issues.iter_mut().find(|issue| issue.number == number);
    issue.unwrap().blocked_by.push(blocker);
}

#[given("que el proyecto tiene estas tareas:")]
fn has_issues(world: &mut AiWorld, step: &Step) {
    for row in &step.table.as_ref().unwrap().rows[1..] {
        let kind = match row[1].as_str() {
            "story" => "story",
            "bug" => "bug",
            _ => "task",
        };
        let issue = world.put_issue(row[0].parse().unwrap(), &row[2], row[4] == "sí");
        issue.issue_type = kind;
        issue.status.clone_from(&row[3]);
        issue.description = Some(row[5].clone()).filter(|text| !text.is_empty());
    }
}

#[given(expr = "que el proyecto tiene además {int} tareas terminadas")]
fn has_many_done(world: &mut AiWorld, many: u32) {
    for number in 100..100 + many {
        let issue = world.put_issue(number, "Una de muchas", true);
        issue.description = Some("Con ñ y detalle. ".repeat(20));
    }
}

#[given(expr = "que {string} comentó {string} en la tarea {int}")]
fn commented(world: &mut AiWorld, author: String, text: String, number: u32) {
    let issue = world.issue(number);
    let comments = world.core.comments.entry(issue).or_default();
    comments.push(Comment {
        author,
        text,
        written_at: "2026-12-22T10:00:00Z".to_owned(),
    });
}

#[given(expr = "que el proyecto tuvo antes la clave {string}")]
fn had_key(world: &mut AiWorld, key: String) {
    world.core.former_key = Some(key);
}

#[given("que el proyecto aún se está preparando")]
fn is_preparing(world: &mut AiWorld) {
    world.core.preparing = true;
}

#[given(expr = "que el asistente ya contestó algo de {int} letras")]
fn answered_long(world: &mut AiWorld, letters: usize) {
    world.said = vec![
        Turn::Person("Dame ideas".to_owned()),
        Turn::Assistant(Reply {
            text: "ñ".repeat(letters),
            ideas: Vec::new(),
        }),
    ];
}

#[then(expr = "de la respuesta anterior el modelo recibió {int} letras")]
fn was_told_part(world: &mut AiWorld, letters: usize) {
    let prompt = world.prompt();
    let Some(Turn::Assistant(reply)) = prompt.before.last() else {
        panic!("no earlier answer");
    };
    assert_eq!(reply.text.chars().count(), letters);
}

#[given(expr = "que el modelo contesta {string}")]
fn answers(world: &mut AiWorld, text: String) {
    world.provider.answers(Reply {
        text,
        ideas: Vec::new(),
    });
}

#[given("que el modelo propone estas ideas:")]
fn proposes(world: &mut AiWorld, step: &Step) {
    let rows = &step.table.as_ref().unwrap().rows[1..];
    let ideas = rows
        .iter()
        .filter_map(|row| Idea::new(IdeaKind::from_id(&row[0]).unwrap(), &row[1], &row[2]));
    world.provider.answers(Reply {
        text: "Aquí van.".to_owned(),
        ideas: ideas.collect(),
    });
}

#[given("que ya se dijo:")]
fn was_said(world: &mut AiWorld, step: &Step) {
    for row in &step.table.as_ref().unwrap().rows[1..] {
        let text = row[1].clone();
        world.said.push(match row[0].as_str() {
            "persona" => Turn::Person(text),
            _ => Turn::Assistant(Reply {
                text,
                ideas: Vec::new(),
            }),
        });
    }
}

#[given(expr = "que ya se propuso la idea {string}")]
fn was_proposed(world: &mut AiWorld, title: String) {
    world.said = vec![
        Turn::Person("Dame ideas".to_owned()),
        Turn::Assistant(Reply {
            text: "Una:".to_owned(),
            ideas: Idea::new(IdeaKind::Story, &title, "").into_iter().collect(),
        }),
    ];
}

#[when(expr = "{string} pregunta {string}")]
async fn asks(world: &mut AiWorld, name: String, question: String) {
    world.ask(&name, &question).await;
}

#[when(expr = "{string} pregunta algo de {int} letras")]
async fn asks_long(world: &mut AiWorld, name: String, letters: usize) {
    world.ask(&name, &"ñ".repeat(letters)).await;
}

#[then(expr = "la respuesta es {string}")]
fn answer_is(world: &mut AiWorld, text: String) {
    let answer = world.answer.as_ref().expect("an answer");
    assert_eq!((answer.reply.text.as_str(), answer.left_out), (&*text, 0));
}

#[then(expr = "el modelo recibió {string}")]
fn was_told(world: &mut AiWorld, text: String) {
    let prompt = world.prompt();
    let before = prompt.before.iter().any(|turn| match turn {
        Turn::Person(said) => said.contains(&text),
        Turn::Assistant(reply) => {
            reply.text.contains(&text) || reply.ideas.iter().any(|idea| idea.title.contains(&text))
        }
    });
    assert!(before || prompt.question.contains(&text));
}

#[then("el modelo no recibió nada")]
fn was_told_nothing(world: &mut AiWorld) {
    assert_eq!(world.provider.asked(), []);
}

#[then(expr = "el modelo leyó {string}")]
fn has_read(world: &mut AiWorld, text: String) {
    assert!(world.read().contains(&text), "{}", world.read());
}

#[then(expr = "el modelo no leyó {string}")]
fn has_not_read(world: &mut AiWorld, text: String) {
    assert!(!world.read().contains(&text));
}

#[then(expr = "se usó el modelo {string} con la clave {string}")]
fn used(world: &mut AiWorld, model: String, key: String) {
    let (used, by, _) = world.provider.asked().pop().unwrap();
    assert_eq!((used, by.tier.id()), (key, model.as_str()));
}

#[then(expr = "se proponen las ideas {string}")]
fn ideas_are(world: &mut AiWorld, expected: String) {
    let answer = world.answer.as_ref().expect("an answer");
    let ideas = answer.reply.ideas.iter();
    let ideas: Vec<_> = ideas
        .map(|idea| format!("{} {}", idea.kind.id(), idea.title))
        .collect();
    assert_eq!(ideas.join(", "), expected);
}

#[then(expr = "el proyecto sigue teniendo {int} tareas")]
fn still_has(world: &mut AiWorld, many: usize) {
    assert_eq!(world.core.project.as_ref().unwrap().issues.len(), many);
}

#[then("la respuesta dice que quedaron tareas fuera")]
fn some_left_out(world: &mut AiWorld) {
    let left_out = world.answer.as_ref().expect("an answer").left_out;
    assert!(left_out > 0);
    let told = format!("[{left_out} more issues");
    assert!(world.read().contains(&told));
}

#[then("lo que leyó el modelo cabe en el límite")]
fn fits(world: &mut AiWorld) {
    let length = world.prompt().project.chars().count();
    assert!(length <= MAX_BRIEF_LENGTH, "{length}");
}

// ---------- choosing the provider (E14-8) ----------

#[given(expr = "que {string} acepta la clave {string}")]
fn accepts_at(world: &mut AiWorld, provider: String, key: String) {
    let provider = Provider::from_id(&provider).unwrap();
    world.provider.accepts_at(provider, &key);
}

#[given(expr = "que {string} conectó {string} con la clave {string} y el modelo {string}")]
async fn was_connected_with(
    world: &mut AiWorld,
    name: String,
    provider: String,
    key: String,
    tier: String,
) {
    let model = model(&provider, &tier);
    world.connect(&name, Some(&key), model).await;
    assert_eq!(world.refusal, None);
}

#[when(expr = "{string} conecta {string} con la clave {string} y el modelo {string}")]
async fn connects_with(
    world: &mut AiWorld,
    name: String,
    provider: String,
    key: String,
    tier: String,
) {
    let model = model(&provider, &tier);
    world.connect(&name, Some(&key), model).await;
}

#[when(expr = "{string} cambia a {string} sin escribir otra clave")]
async fn changes_provider(world: &mut AiWorld, name: String, provider: String) {
    world.connect(&name, None, model(&provider, "best")).await;
}

#[then(expr = "la IA queda conectada con {string} y el modelo {string}")]
async fn is_connected_with(world: &mut AiWorld, provider: String, tier: String) {
    let seen = world.view("ana").await.unwrap();
    let expected = AiView::On {
        model: Some(model(&provider, &tier)),
        may_configure: true,
        can_connect: true,
    };
    assert_eq!(seen, expected);
}

#[then(expr = "la clave de {string} no llegó a ningún otro proveedor")]
fn key_stayed(world: &mut AiWorld, provider: String) {
    let provider = Provider::from_id(&provider).unwrap();
    let seen = world.provider.seen();
    assert!(!seen.is_empty());
    assert!(seen.iter().all(|(to, _)| *to == provider), "{seen:?}");
}

#[then(expr = "contestó {string} con el modelo {string} y la clave {string}")]
fn answered_by(world: &mut AiWorld, provider: String, tier: String, key: String) {
    let (used, by, _) = world.provider.asked().pop().unwrap();
    assert_eq!((used, by), (key, model(&provider, &tier)));
}

fn main() {
    futures::executor::block_on(
        AiWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit("tests/features"),
    );
}
