use super::ports::{AccountRepository, StorageError};
use crate::domain::AccountId;

/// Query of local mode (E13-1, D63): which account every request of the
/// desktop acts as. In local mode nobody logs in, so this takes the place of
/// [`super::Authenticate`]: the HTTP adapter asks it on each request and
/// hands the answer to the use cases as their actor, which still authorize
/// it with its role in the organization.
///
/// It has no actor of its own: it is how the actor is learned. `None` while
/// the local workspace is not open, and also once its account is
/// deactivated, as a session of a deactivated account stops working.
pub struct FindLocalAccount<'a, A> {
    accounts: &'a A,
}

impl<'a, A> FindLocalAccount<'a, A>
where
    A: AccountRepository,
{
    pub fn new(accounts: &'a A) -> Self {
        Self { accounts }
    }

    pub async fn execute(&self) -> Result<Option<AccountId>, StorageError> {
        let account = self.accounts.find_local().await?;
        Ok(account
            .filter(|account| account.is_active())
            .map(|account| account.id()))
    }
}
