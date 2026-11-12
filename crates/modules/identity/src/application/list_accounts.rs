use super::ports::{AccountRepository, StorageError};
use crate::domain::{Account, AccountId, ServerRole};

/// What a person sees of an account of the server. Never its password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSummary {
    pub id: AccountId,
    pub username: String,
    pub server_role: ServerRole,
    pub active: bool,
    /// Shown only to a server admin and to the person it belongs to.
    pub email: Option<String>,
}

/// Why the accounts were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListAccountsError {
    /// Only an active account of the server sees who else has one.
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for ListAccountsError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: a person sees who has an account in the server (E1-5).
pub struct ListAccounts<'a, A> {
    accounts: &'a A,
}

impl<'a, A: AccountRepository> ListAccounts<'a, A> {
    pub fn new(accounts: &'a A) -> Self {
        Self { accounts }
    }

    /// `actor` is the account that asks. Every account is listed, active or
    /// not, in alphabetical order of username. Emails are personal data:
    /// a server admin sees all of them, anyone else only their own.
    pub async fn execute(
        &self,
        actor: AccountId,
    ) -> Result<Vec<AccountSummary>, ListAccountsError> {
        let actor = self.accounts.find_by_id(actor).await?;
        let Some(actor) = actor.filter(Account::is_active) else {
            return Err(ListAccountsError::NotAllowed);
        };
        let sees_every_email = actor.server_role() == ServerRole::Admin;

        let mut summaries: Vec<_> = self
            .accounts
            .list()
            .await?
            .into_iter()
            .map(|account| {
                let shows_email = sees_every_email || account.id() == actor.id();
                AccountSummary {
                    id: account.id(),
                    username: account.username().as_str().to_owned(),
                    server_role: account.server_role(),
                    active: account.is_active(),
                    email: account
                        .email()
                        .filter(|_| shows_email)
                        .map(|email| email.as_str().to_owned()),
                }
            })
            .collect();
        summaries.sort_by(|a, b| a.username.cmp(&b.username));
        Ok(summaries)
    }
}
