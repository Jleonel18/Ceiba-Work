use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::application::ports::{GitHub, GitHubError, Since, TokenVault, VaultError};
use crate::domain::{AccessToken, Activity, RepositoryName, SealedToken};

type Hook = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct State {
    name: Option<RepositoryName>,
    tokens: BTreeSet<String>,
    activity: Activity,
    failure: Option<GitHubError>,
    found: usize,
    asked: Vec<String>,
    meanwhile: Option<Hook>,
}

/// A GitHub with one repository. Clones are the same one.
#[derive(Clone, Default)]
pub struct FakeGitHub {
    state: Arc<Mutex<State>>,
}

impl fmt::Debug for FakeGitHub {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("FakeGitHub").finish_non_exhaustive()
    }
}

impl FakeGitHub {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn has(&self, name: Option<RepositoryName>) {
        self.state().name = name;
    }

    /// A token that GitHub knows, and that opens the repository.
    pub fn accepts(&self, token: &str) {
        self.state().tokens.insert(token.to_owned());
    }

    pub fn revokes_every_token(&self) {
        self.state().tokens.clear();
    }

    /// Answers that to everything, until told `None`.
    pub fn fails(&self, failure: Option<GitHubError>) {
        self.state().failure = failure;
    }

    pub fn change(&self, change: impl FnOnce(&mut Activity)) {
        change(&mut self.state().activity);
    }

    /// Runs that while it answers the next question for the activity.
    pub fn meanwhile(&self, hook: impl FnOnce() + Send + 'static) {
        self.state().meanwhile = Some(Box::new(hook));
    }

    /// How many times a repository was looked for.
    pub fn times_found(&self) -> usize {
        self.state().found
    }

    /// The token of each question for the activity.
    pub fn asked(&self) -> Vec<String> {
        self.state().asked.clone()
    }

    fn check(
        state: &State,
        name: &RepositoryName,
        token: &AccessToken,
    ) -> Result<RepositoryName, GitHubError> {
        if let Some(failure) = &state.failure {
            return Err(failure.clone());
        }
        if !state.tokens.contains(token.expose()) {
            return Err(GitHubError::TokenRefused);
        }
        let known = state.name.as_ref().filter(|known| *known == name);
        known.cloned().ok_or(GitHubError::RepositoryNotFound)
    }
}

impl GitHub for FakeGitHub {
    async fn find(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
    ) -> Result<RepositoryName, GitHubError> {
        let mut state = self.state();
        state.found += 1;
        Self::check(&state, repository, token)
    }

    async fn activity(
        &self,
        repository: &RepositoryName,
        token: &AccessToken,
        _: Since,
    ) -> Result<Activity, GitHubError> {
        let hook = self.state().meanwhile.take();
        if let Some(hook) = hook {
            hook();
        }
        let mut state = self.state();
        state.asked.push(token.expose().to_owned());
        Self::check(&state, repository, token)?;
        Ok(state.activity.clone())
    }
}

/// Seals nothing: it writes down the key, the purpose and the token.
#[derive(Debug, Clone, Default)]
pub struct FakeVault {
    pub key: Option<String>,
}

impl TokenVault for FakeVault {
    fn has_key(&self) -> bool {
        self.key.is_some()
    }

    fn seal(&self, token: &AccessToken, purpose: &str) -> Result<SealedToken, VaultError> {
        let key = self.key.as_ref().ok_or(VaultError::NoKey)?;
        let reversed: String = token.expose().chars().rev().collect();
        Ok(SealedToken::from_text(format!(
            "{key}|{purpose}|{reversed}"
        )))
    }

    fn open(&self, sealed: &SealedToken, purpose: &str) -> Result<AccessToken, VaultError> {
        let key = self.key.as_ref().ok_or(VaultError::NoKey)?;
        let reversed = sealed
            .as_str()
            .strip_prefix(&format!("{key}|{purpose}|"))
            .ok_or(VaultError::Unreadable)?;
        let token: String = reversed.chars().rev().collect();
        AccessToken::new(&token).ok_or(VaultError::Unreadable)
    }
}
