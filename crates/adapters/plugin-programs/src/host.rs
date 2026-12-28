//! The application's side: the ports of GitHub and of the AI providers,
//! answered by their programs (E11-5).
//!
//! Each question starts its program, writes it in its input and reads the
//! answer from its output. Tokens and keys go only that way, never in the
//! arguments or the environment (D91).

use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use ceiba_ai::application::ports::{AiProvider, Prompt, ProviderError};
use ceiba_ai::domain::{ApiKey, Model, Reply};
use ceiba_github::application::ports::{GitHub, GitHubError, Since};
use ceiba_github::domain::{AccessToken, Activity, RepositoryName};
use ceiba_plugins::domain::Plugin;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Semaphore;

use crate::child;
use crate::store::PluginStore;
use crate::wire;

/// Everything asked of GitHub: many pages, each with its own limit.
const GITHUB_TIME_LIMIT: Duration = Duration::from_secs(180);

/// A little more than the providers give themselves, so that theirs is the
/// answer.
const AI_TIME_LIMIT: Duration = Duration::from_secs(190);

const GITHUB_ANSWER_LIMIT: u64 = 25 * 1024 * 1024;
const AI_ANSWER_LIMIT: u64 = 10 * 1024 * 1024;

/// How many programs run at once, at most: each one takes memory.
const GITHUB_AT_ONCE: usize = 2;
const AI_AT_ONCE: usize = 4;

/// Why there is no answer.
enum Failure {
    /// The program is not here, or is not the one Ceiba signed.
    Missing,
    /// With the detail for the logs: never what was asked or answered.
    Failed(String),
}

/// The program of one plugin, and how it is run.
#[derive(Debug, Clone)]
struct Program {
    store: PluginStore,
    plugin: Plugin,
    environment: Vec<(String, String)>,
    time_limit: Duration,
    answer_limit: u64,
    places: Arc<Semaphore>,
}

impl Program {
    fn new(
        store: PluginStore,
        plugin: Plugin,
        time_limit: Duration,
        answer_limit: u64,
        at_once: usize,
    ) -> Self {
        Self {
            store,
            plugin,
            environment: Vec::new(),
            time_limit,
            answer_limit,
            places: Arc::new(Semaphore::new(at_once)),
        }
    }

    async fn ask<Q: Serialize, A: DeserializeOwned>(&self, question: &Q) -> Result<A, Failure> {
        let failed = |what: &str| Failure::Failed(what.to_owned());
        let _place = self
            .places
            .acquire()
            .await
            .map_err(|_| failed("it cannot be run"))?;
        let path = self
            .store
            .program(self.plugin)
            .await
            .ok_or(Failure::Missing)?;
        let question =
            serde_json::to_vec(question).map_err(|_| failed("the question cannot be written"))?;
        let answer = self.run(&path, question).await?;
        serde_json::from_slice(&answer).map_err(|_| failed("unreadable answer"))
    }

    /// Runs the program once. Whatever goes wrong, it is not running when
    /// this returns.
    async fn run(&self, path: &Path, question: Vec<u8>) -> Result<Vec<u8>, Failure> {
        let mut child = child::command(path)
            .envs(self.environment.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // Nothing of it is kept: it could quote what it was asked.
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| Failure::Failed(format!("it did not start: {error}")))?;
        let input = child.stdin.take();
        // Written while the answer is read: a long question and a long
        // answer must not wait for each other. A program that does not read
        // it all is judged by what it answers.
        let writing = tokio::spawn(async move {
            if let Some(mut input) = input {
                let _ = input.write_all(&question).await;
            }
        });
        let output = child.stdout.take();
        let limit = self.answer_limit;
        let exchange = async {
            let output = output.ok_or("it has no output")?;
            let mut answer = Vec::new();
            output
                .take(limit + 1)
                .read_to_end(&mut answer)
                .await
                .map_err(|_| "its output could not be read")?;
            if answer.len() as u64 > limit {
                return Err("it answers too much");
            }
            let status = child.wait().await.map_err(|_| "it was lost")?;
            if !status.success() {
                return Err("it ended with an error");
            }
            Ok(answer)
        };
        let answered = tokio::time::timeout(self.time_limit, exchange)
            .await
            .unwrap_or(Err("it took too long"));
        writing.abort();
        match answered {
            Ok(answer) => Ok(answer),
            Err(what) => {
                // Kills it and waits for it, if it is still there.
                let _ = child.kill().await;
                Err(Failure::Failed(what.to_owned()))
            }
        }
    }
}

/// GitHub, asked through the program of the GitHub plugin.
#[derive(Debug, Clone)]
pub struct ProgramGitHub(Program);

impl ProgramGitHub {
    pub fn new(store: PluginStore) -> Self {
        Self(Program::new(
            store,
            Plugin::GitHub,
            GITHUB_TIME_LIMIT,
            GITHUB_ANSWER_LIMIT,
            GITHUB_AT_ONCE,
        ))
    }

    /// With those variables in the environment of the program, besides the
    /// application's: for a GitHub Enterprise Server or tests. Never for a
    /// token.
    pub fn with_environment(mut self, variables: Vec<(String, String)>) -> Self {
        self.0.environment = variables;
        self
    }

    /// With another time limit for each question: for tests.
    pub fn with_time_limit(mut self, limit: Duration) -> Self {
        self.0.time_limit = limit;
        self
    }

    async fn ask(
        &self,
        question: &wire::GitHubQuestion,
    ) -> Result<wire::GitHubAnswer, GitHubError> {
        self.0.ask(question).await.map_err(|failure| match failure {
            Failure::Missing => GitHubError::NotDownloaded,
            Failure::Failed(detail) => GitHubError::Unreachable(detail),
        })
    }
}

impl GitHub for ProgramGitHub {
    async fn find(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
    ) -> Result<RepositoryName, GitHubError> {
        let question = wire::GitHubQuestion::find(repository, token);
        self.ask(&question).await?.found()
    }

    async fn activity(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
        since: Since,
    ) -> Result<Activity, GitHubError> {
        let question = wire::GitHubQuestion::activity(repository, token, since);
        self.ask(&question).await?.activity()
    }
}

/// The AI providers, asked through the program of the AI plugin.
#[derive(Debug, Clone)]
pub struct ProgramAi(Program);

impl ProgramAi {
    pub fn new(store: PluginStore) -> Self {
        Self(Program::new(
            store,
            Plugin::Ai,
            AI_TIME_LIMIT,
            AI_ANSWER_LIMIT,
            AI_AT_ONCE,
        ))
    }

    /// With those variables in the environment of the program, besides the
    /// application's: for a gateway to a provider or tests. Never for a key.
    pub fn with_environment(mut self, variables: Vec<(String, String)>) -> Self {
        self.0.environment = variables;
        self
    }

    /// With another time limit for each question: for tests.
    pub fn with_time_limit(mut self, limit: Duration) -> Self {
        self.0.time_limit = limit;
        self
    }

    async fn ask(&self, question: &wire::AiQuestion) -> Result<wire::AiAnswer, ProviderError> {
        self.0.ask(question).await.map_err(|failure| match failure {
            Failure::Missing => ProviderError::NotDownloaded,
            Failure::Failed(detail) => ProviderError::Unavailable(detail),
        })
    }
}

impl AiProvider for ProgramAi {
    fn model_name(&self, model: Model) -> &'static str {
        ceiba_ai_providers::model_name(model)
    }

    async fn check(&self, key: &ApiKey, model: Model) -> Result<(), ProviderError> {
        let question = wire::AiQuestion::check(key, model);
        self.ask(&question).await?.checked()
    }

    async fn answer(
        &self,
        key: &ApiKey,
        model: Model,
        prompt: &Prompt,
    ) -> Result<Reply, ProviderError> {
        let question = wire::AiQuestion::answer(key, model, prompt);
        self.ask(&question).await?.replied()
    }
}
