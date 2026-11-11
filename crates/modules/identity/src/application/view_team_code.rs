use super::ports::{AccountRepository, StorageError};
use crate::domain::{AccountId, ServerRole, TeamCode};

/// Why the team code was not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewTeamCodeError {
    /// Only an active server admin sees the team code.
    NotServerAdmin,
    Storage(StorageError),
}

impl From<StorageError> for ViewTeamCodeError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Use case: the server admin reads the team code to share it with the
/// people who should be able to register (E1-2).
pub struct ViewTeamCode<'a, A> {
    accounts: &'a A,
}

impl<'a, A: AccountRepository> ViewTeamCode<'a, A> {
    pub fn new(accounts: &'a A) -> Self {
        Self { accounts }
    }

    /// `actor` is the account that asks.
    pub async fn execute(&self, actor: AccountId) -> Result<TeamCode, ViewTeamCodeError> {
        let is_admin = self
            .accounts
            .find_by_id(actor)
            .await?
            .is_some_and(|account| {
                account.is_active() && account.server_role() == ServerRole::Admin
            });
        if !is_admin {
            return Err(ViewTeamCodeError::NotServerAdmin);
        }

        // An admin exists, so the first account does, and the code with it.
        self.accounts.team_code().await?.ok_or_else(|| {
            ViewTeamCodeError::Storage(StorageError {
                message: "the server has accounts but no team code".to_owned(),
            })
        })
    }
}
