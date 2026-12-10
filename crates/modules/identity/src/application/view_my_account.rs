use super::ports::{AccountRepository, StorageError};
use crate::domain::AccountId;

/// What a person sees of their own account. Never the password, nor its
/// hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyAccount {
    pub account_id: AccountId,
    pub username: String,
    /// Accounts created before the email was required have none (D8).
    pub email: Option<String>,
}

/// Use case: a person learns which account they are logged in with, so the
/// client shows their username and email (E13-3).
///
/// No role is checked: an account only ever asks about itself, as with
/// `ListSessions`.
pub struct ViewMyAccount<'a, A> {
    accounts: &'a A,
}

impl<'a, A> ViewMyAccount<'a, A>
where
    A: AccountRepository,
{
    pub fn new(accounts: &'a A) -> Self {
        Self { accounts }
    }

    /// `actor` is the account that asks. `None` when no account has that
    /// identifier.
    pub async fn execute(&self, actor: AccountId) -> Result<Option<MyAccount>, StorageError> {
        let account = self.accounts.find_by_id(actor).await?;
        Ok(account.map(|account| MyAccount {
            account_id: account.id(),
            username: account.username().as_str().to_owned(),
            email: account.email().map(|email| email.as_str().to_owned()),
        }))
    }
}
