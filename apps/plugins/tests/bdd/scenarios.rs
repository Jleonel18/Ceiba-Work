//! The steps of E11-5.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use ceiba_ai::application::ports::{AiProvider, Prompt, ProviderError};
use ceiba_ai::domain::{ApiKey, Model, ModelTier, Provider, Reply, Turn};
use ceiba_ai_providers::AiProviders;
use ceiba_github::application::ports::{GitHub, GitHubError, Since};
use ceiba_github::domain::{AccessToken, Activity, RepositoryName};
use ceiba_github_api::GitHubApi;
use ceiba_kernel::Timestamp;
use ceiba_plugin_programs::{PluginStore, ProgramAi, ProgramGitHub, Source, sign, system};
use ceiba_plugins::application::ports::PluginPrograms;
use ceiba_plugins::domain::Plugin;
use cucumber::{World, given, then, when};
use tempfile::TempDir;

use crate::server;

const VERSION: &str = "1.2.0";

/// The programs built here are not optimized, and may carry what a debugger
/// reads.
const PROGRAM_LIMIT: u64 = 512 * 1024 * 1024;

const MODEL: Model = Model {
    provider: Provider::Claude,
    tier: ModelTier::Best,
};

/// What the programs that misbehave do, after writing down that they run.
const COUNTS: &str = "{ echo \"$# $*\"; env; } > \"$0.seen\"\ncat > \"$0.asked\"\necho no";

/// What a question to a program gave.
#[derive(Debug, Default)]
struct Answers {
    found: Option<Result<RepositoryName, GitHubError>>,
    activity: Option<Result<Activity, GitHubError>>,
    reply: Option<Result<Reply, ProviderError>>,
    checked: Option<Result<(), ProviderError>>,
}

#[derive(Debug, World)]
#[world(init = Self::new)]
struct AppWorld {
    /// Where the programs are published, downloaded to, and where the
    /// scripts write what they saw.
    published: TempDir,
    computer: TempDir,
    scripts: TempDir,
    /// The address of the server of test.
    address: String,
    /// The repository that is asked about.
    repository: String,
    /// What the program that misbehaves does; `None`, there is none.
    does: Option<&'static str>,
    time_limit: Option<Duration>,
    answers: Answers,
}

impl AppWorld {
    fn new() -> Self {
        Self {
            published: tempfile::tempdir().unwrap(),
            computer: tempfile::tempdir().unwrap(),
            scripts: tempfile::tempdir().unwrap(),
            address: String::new(),
            repository: String::new(),
            does: None,
            time_limit: None,
            answers: Answers::default(),
        }
    }

    /// Publishes those programs, signed, and downloads them.
    async fn install(&self, programs: &[(Plugin, Vec<u8>)]) -> PluginStore {
        let (private, public) = sign::new_key().unwrap();
        let source = Source::at(&format!("file://{}", self.published.path().display())).unwrap();
        let folder = self.computer.path().join("plugins");
        let store = PluginStore::new(folder, source, Some(public), VERSION)
            .with_program_limit(PROGRAM_LIMIT);
        for (plugin, program) in programs {
            let id = plugin.id();
            let path = self
                .published
                .path()
                .join(format!("ceiba-plugin-{id}-{}", system()));
            fs::write(&path, program).unwrap();
            let signature = sign::sign(&private, id, VERSION, &system(), program).unwrap();
            fs::write(format!("{}.sig", path.display()), signature).unwrap();
            store.download(*plugin).await.unwrap();
        }
        store
    }

    /// The two real programs.
    async fn real(&self) -> PluginStore {
        let github = fs::read(env!("CARGO_BIN_EXE_ceiba-plugin-github")).unwrap();
        let ai = fs::read(env!("CARGO_BIN_EXE_ceiba-plugin-ai")).unwrap();
        self.install(&[(Plugin::GitHub, github), (Plugin::Ai, ai)])
            .await
    }

    /// Both plugins with a script that writes its process, and does that.
    async fn fake(&self, does: &str) -> PluginStore {
        let script = format!(
            "#!/bin/sh\necho $$ > \"{}\"\n{does}\n",
            self.scripts.path().join("pid").display()
        );
        // What it sees is written here, and not besides the program.
        let seen = self.scripts.path().join("script");
        let script = script.replace("$0", &seen.display().to_string());
        let script = script.into_bytes();
        self.install(&[(Plugin::GitHub, script.clone()), (Plugin::Ai, script)])
            .await
    }

    async fn github(&self) -> ProgramGitHub {
        let github = ProgramGitHub::new(self.real().await);
        github.with_environment(vec![(
            "CEIBA_GITHUB_API_URL".to_owned(),
            self.address.clone(),
        )])
    }

    async fn ai(&self) -> ProgramAi {
        let ai = ProgramAi::new(self.real().await);
        ai.with_environment(vec![("CEIBA_AI_API_URL".to_owned(), self.address.clone())])
    }

    /// The provider asked without a program.
    fn direct_ai(&self) -> AiProviders {
        AiProviders::default()
            .with(Provider::Claude, &self.address)
            .unwrap()
    }
}

fn name(text: &str) -> RepositoryName {
    RepositoryName::parse(text).unwrap()
}

fn token() -> AccessToken {
    AccessToken::new("gh-token").unwrap()
}

fn key(text: &str) -> ApiKey {
    ApiKey::new(text).unwrap()
}

fn since() -> Since {
    Since {
        commits: Timestamp::parse_rfc3339("2026-10-01T00:00:00Z").unwrap(),
        pulls: Timestamp::parse_rfc3339("2026-11-01T00:00:00Z").unwrap(),
    }
}

fn prompt() -> Prompt {
    Prompt {
        instructions: "Be brief.".into(),
        project: "Project TIE\n".to_owned(),
        before: vec![
            Turn::Person("Dame ideas".to_owned()),
            Turn::Assistant(Reply {
                text: "Sí.".to_owned(),
                ideas: Vec::new(),
            }),
        ],
        details: "Now it is today.\n".to_owned(),
        question: "¿Otra?".to_owned(),
    }
}

#[given(expr = "un GitHub de prueba con el repositorio {string}")]
fn a_github(world: &mut AppWorld, repository: String) {
    world.address = server::github(repository);
}

#[given("un GitHub de prueba que no acepta el token")]
fn a_github_that_refuses(world: &mut AppWorld) {
    world.address = server::github_that_refuses();
}

#[given("un proveedor de IA de prueba")]
fn a_provider(world: &mut AppWorld) {
    world.address = server::provider();
}

#[given("un proveedor de IA de prueba que no acepta la clave")]
fn a_provider_that_refuses(world: &mut AppWorld) {
    world.address = server::provider_that_refuses();
}

#[when(expr = "la aplicación busca el repositorio {string} con el programa")]
async fn find(world: &mut AppWorld, repository: String) {
    let github = world.github().await;
    world.answers.found = Some(github.find(&name(&repository), &token()).await);
}

#[then(expr = "la respuesta es {string}")]
fn found(world: &mut AppWorld, expected: String) {
    let found = world.answers.found.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(found.to_string(), expected);
}

#[when(expr = "la aplicación pide la actividad de {string} con el programa")]
async fn activity(world: &mut AppWorld, repository: String) {
    let github = world.github().await;
    let answer = github.activity(&name(&repository), &token(), since()).await;
    world.answers.activity = Some(answer);
    world.repository = repository;
}

#[then("la actividad es la misma que sin el programa")]
async fn same_activity(world: &mut AppWorld) {
    let direct = GitHubApi::at(&world.address).unwrap();
    let expected = direct
        .activity(&name(&world.repository), &token(), since())
        .await;
    let activity = expected.as_ref().unwrap();
    // Not two empty answers.
    assert!(!activity.commits.is_empty() && !activity.pulls.is_empty());
    assert_eq!(world.answers.activity, Some(expected));
}

#[then("falla porque GitHub no acepta el token")]
fn token_refused(world: &mut AppWorld) {
    assert_eq!(world.answers.found, Some(Err(GitHubError::TokenRefused)));
}

#[when("la aplicación le hace una pregunta con el programa")]
async fn answer(world: &mut AppWorld) {
    let ai = world.ai().await;
    let reply = ai.answer(&key("sk-test"), MODEL, &prompt()).await;
    world.answers.reply = Some(reply);
}

#[then("la respuesta es la misma que sin el programa")]
async fn same_reply(world: &mut AppWorld) {
    let direct = world.direct_ai();
    let expected = direct.answer(&key("sk-test"), MODEL, &prompt()).await;
    assert!(!expected.as_ref().unwrap().ideas.is_empty());
    assert_eq!(world.answers.reply, Some(expected));
}

#[when("la aplicación comprueba la clave con el programa")]
async fn check(world: &mut AppWorld) {
    let ai = world.ai().await;
    world.answers.checked = Some(ai.check(&key("sk-wrong"), MODEL).await);
}

#[then("falla porque el proveedor no acepta la clave")]
fn key_refused(world: &mut AppWorld) {
    assert_eq!(world.answers.checked, Some(Err(ProviderError::KeyRefused)));
}

#[given("un programa que cuenta sus argumentos y su entorno")]
fn a_program_that_counts(_world: &mut AppWorld) {}

#[when(expr = "la aplicación le pregunta algo con la clave {string}")]
async fn ask_with_key(world: &mut AppWorld, secret: String) {
    let ai = ProgramAi::new(world.fake(COUNTS).await);
    let checked = ai.check(&key(&secret), MODEL).await;
    assert!(matches!(checked, Err(ProviderError::Unavailable(_))));
}

#[then(expr = "ni los argumentos ni el entorno llevan {string}")]
fn not_seen(world: &mut AppWorld, secret: String) {
    let read = |file: &str| fs::read_to_string(world.scripts.path().join(file)).unwrap();
    let seen = read("script.seen");
    // No argument at all, and it did see an environment.
    assert!(seen.starts_with("0 \n") && seen.contains("PATH="), "{seen}");
    assert!(!seen.contains(&secret), "{seen}");
    // It did get it, by its input.
    assert!(read("script.asked").contains(&secret));
}

#[given("un programa que no termina nunca")]
fn never_ends(world: &mut AppWorld) {
    world.time_limit = Some(Duration::from_secs(1));
    world.does = Some("exec sleep 600");
}

#[given("un programa que responde algo que no se lee")]
fn unreadable(world: &mut AppWorld) {
    world.does = Some("cat > /dev/null\necho '{\"answer\":'");
}

#[given("un programa que responde sin parar")]
fn never_stops(world: &mut AppWorld) {
    world.does = Some("exec yes");
}

#[given("un programa que termina con un error")]
fn fails(world: &mut AppWorld) {
    // What it says is good, but it did not end well.
    world.does =
        Some("cat > /dev/null\necho '{\"answer\":\"found\",\"repository\":\"a/b\"}'\nexit 3");
}

#[given("un equipo sin programas")]
fn no_programs(_world: &mut AppWorld) {}

#[when("la aplicación le pregunta algo")]
async fn ask(world: &mut AppWorld) {
    // Without a script, the computer has no program.
    let store = match world.does {
        None => world.install(&[]).await,
        Some(does) => world.fake(does).await,
    };
    let mut github = ProgramGitHub::new(store);
    if let Some(limit) = world.time_limit {
        github = github.with_time_limit(limit);
    }
    world.answers.found = Some(github.find(&name("a/b"), &token()).await);
}

#[then("falla porque no contesta")]
fn no_answer(world: &mut AppWorld) {
    let found = &world.answers.found;
    assert!(
        matches!(found, Some(Err(GitHubError::Unreachable(_)))),
        "{found:?}"
    );
}

#[then("el programa ya no está en marcha")]
fn not_running(world: &mut AppWorld) {
    let pid = fs::read_to_string(world.scripts.path().join("pid")).unwrap();
    let alive = Command::new("sh")
        .args(["-c", "kill -0 \"$0\" 2> /dev/null", pid.trim()])
        .status()
        .unwrap();
    assert!(!alive.success(), "{pid}");
}

#[then("falla porque falta su programa")]
fn missing(world: &mut AppWorld) {
    assert_eq!(world.answers.found, Some(Err(GitHubError::NotDownloaded)));
}

pub fn run() {
    let feature = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../crates/adapters/plugin-programs/tests/features/\
         E11-5-hablar-con-un-programa.feature",
    );
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(
        AppWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            .run_and_exit(feature),
    );
}
