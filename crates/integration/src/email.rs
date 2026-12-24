//! What the email plugin asks of the modules and of the notifications
//! plugin (E15, D75).

use ceiba_email::application::ports::{Core, StorageError, Unread};
use ceiba_email::domain::{AccountId, News, OrganizationId, What};
use ceiba_identity::application::ports::{AccountRepository, OrganizationRepository};
use ceiba_identity::application::{CheckOrganizationPermission, ViewMyAccount};
use ceiba_identity::domain::{
    AccountId as IdentityAccountId, OrganizationAction, OrganizationId as IdentityOrganizationId,
};
use ceiba_kernel::{Clock, Id};
use ceiba_notifications::application::ports::{Core as BellCore, NotificationRepository};
use ceiba_notifications::application::{BellItem, TakeForRelay};
use ceiba_notifications::domain::{NotificationId, Reason};
use ceiba_plugins::application::IsPluginChosen;
use ceiba_plugins::application::ports::PluginChoiceRepository;
use ceiba_plugins::domain::{OrganizationId as PluginsOrganizationId, Plugin};

/// The plugin's [`Core`], over the use cases of identity, plugins and
/// notifications.
#[derive(Debug, Clone)]
pub struct EmailCore<A, O, L, N, B, C> {
    pub accounts: A,
    pub organizations: O,
    pub choices: L,
    pub notifications: N,
    /// What the notifications plugin itself asks of the modules.
    pub bell: B,
    pub clock: C,
}

fn failed(message: String) -> StorageError {
    StorageError { message }
}

fn news(item: BellItem) -> News {
    let told = item.notification;
    News {
        what: match told.reason {
            Reason::Assigned => What::Assigned,
            Reason::Mentioned => What::Mentioned,
            Reason::Commented => What::Commented,
            Reason::Attached => What::Attached,
            Reason::StatusChanged { to } => What::StatusChanged(to),
        },
        actor: told.actor_name,
        project: told.project_id.as_id(),
        issue: told.issue_id.as_id(),
        issue_key: item.issue_key,
        issue_title: told.issue_title,
        occurred_at: told.occurred_at,
    }
}

impl<A, O, L, N, B, C> Core for EmailCore<A, O, L, N, B, C>
where
    A: AccountRepository + Sync,
    O: OrganizationRepository + Sync,
    L: PluginChoiceRepository + Sync,
    N: NotificationRepository + Sync,
    B: BellCore + Sync,
    C: Clock + Sync,
{
    async fn is_chosen(&self, organization: OrganizationId) -> Result<bool, StorageError> {
        IsPluginChosen::new(&self.choices)
            .execute(
                PluginsOrganizationId::new(organization.as_id()),
                Plugin::Email,
            )
            .await
            .map_err(|error| failed(error.message))
    }

    async fn belongs(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        CheckOrganizationPermission::new(&self.accounts, &self.organizations)
            .execute(
                IdentityAccountId::new(account.as_id()),
                IdentityOrganizationId::new(organization.as_id()),
                OrganizationAction::UseProjects,
            )
            .await
            .map_err(|error| failed(error.message))
    }

    async fn address(&self, account: AccountId) -> Result<Option<String>, StorageError> {
        ViewMyAccount::new(&self.accounts)
            .execute(IdentityAccountId::new(account.as_id()))
            .await
            .map(|account| account?.email)
            .map_err(|error| failed(error.message))
    }

    async fn organization_name(
        &self,
        organization: OrganizationId,
    ) -> Result<Option<String>, StorageError> {
        self.organizations
            .find_by_id(IdentityOrganizationId::new(organization.as_id()))
            .await
            .map(|found| found.map(|found| found.name().as_str().to_owned()))
            .map_err(|error| failed(error.message))
    }

    async fn take_unread(&self) -> Result<Option<Unread>, StorageError> {
        let relay = TakeForRelay::new(&self.notifications, &self.bell, &self.clock)
            .execute()
            .await
            .map_err(|error| failed(error.message))?;
        Ok(relay.map(|relay| Unread {
            recipient: AccountId::new(relay.recipient.as_id()),
            organization: OrganizationId::new(relay.organization.as_id()),
            taken: relay.taken.iter().map(NotificationId::as_id).collect(),
            news: relay.items.into_iter().map(news).collect(),
        }))
    }

    async fn settle(&self, taken: &[Id]) -> Result<(), StorageError> {
        let taken: Vec<_> = taken.iter().copied().map(NotificationId::new).collect();
        self.notifications
            .relayed(&taken)
            .await
            .map_err(|error| failed(error.message))
    }
}
