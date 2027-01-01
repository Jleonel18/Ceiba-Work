//! What the notifications plugin asks of the modules, and the events of
//! issues it is told of (E9-1, D72).

use ceiba_identity::application::ports::{AccountRepository, OrganizationRepository};
use ceiba_identity::application::{CheckOrganizationPermission, ListMyOrganizations};
use ceiba_identity::domain::{
    AccountId as IdentityAccountId, OrganizationAction, OrganizationId as IdentityOrganizationId,
    Username,
};
use ceiba_issues::application::ports::{
    EventPublisher as IssuesEventPublisher, IssueAction, IssueRepository, ProjectAccess,
    ProjectPermission,
};
use ceiba_issues::application::{DescribeIssue, IssueText, WatchIssue, WatchIssueError};
use ceiba_issues::domain::{
    AccountId as IssuesAccountId, CommentId as IssuesCommentId, IssueEvent, IssueField,
    IssueId as IssuesIssueId, OrganizationId as IssuesOrganizationId, ProjectId as IssuesProjectId,
};
use ceiba_kernel::{Clock, EventHandler, HandlerError, Id, IdGenerator, Subscription};
use ceiba_notifications::application::NotifyActivity;
use ceiba_notifications::application::ports::{Core, NotificationRepository, StorageError};
use ceiba_notifications::domain::{
    AccountId, Activity, CommentId, IssueId, IssueNow, OrganizationId, ProjectId, What,
};
use ceiba_plugins::application::IsPluginChosen;
use ceiba_plugins::application::ports::PluginChoiceRepository;
use ceiba_plugins::domain::{OrganizationId as PluginsOrganizationId, Plugin};
use ceiba_projects::application::ports::{OrganizationAccess, ProjectRepository};

use crate::ProjectsIssueAccess;
use crate::plugins::is_on;

/// The plugin's [`Core`], over the use cases of identity, projects, issues
/// and plugins.
#[derive(Debug, Clone)]
pub struct NotificationsCore<A, O, P, X, I, L, E, C, G> {
    pub accounts: A,
    pub organizations: O,
    pub access: ProjectsIssueAccess<P, X>,
    pub issues: I,
    pub choices: L,
    pub events: E,
    pub clock: C,
    pub ids: G,
}

fn failed(message: String) -> StorageError {
    StorageError { message }
}

fn issues_place(
    organization: OrganizationId,
    project: ProjectId,
) -> (IssuesOrganizationId, IssuesProjectId) {
    (
        IssuesOrganizationId::new(organization.as_id()),
        IssuesProjectId::new(project.as_id()),
    )
}

impl<A, O, P, X, I, L, E, C, G> Core for NotificationsCore<A, O, P, X, I, L, E, C, G>
where
    A: AccountRepository + Sync,
    O: OrganizationRepository + Sync,
    P: ProjectRepository + Sync,
    X: OrganizationAccess + Sync,
    I: IssueRepository + Sync,
    L: PluginChoiceRepository + Sync,
    E: IssuesEventPublisher + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    async fn is_chosen(&self, organization: OrganizationId) -> Result<bool, StorageError> {
        IsPluginChosen::new(&self.choices)
            .execute(
                PluginsOrganizationId::new(organization.as_id()),
                Plugin::Notifications,
            )
            .await
            .map_err(|error| failed(error.message))
    }

    async fn is_on(
        &self,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<bool, StorageError> {
        let (organization, project) = (organization.as_id(), project.as_id());
        is_on(&self.choices, Plugin::Notifications, organization, project)
            .await
            .map_err(failed)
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

    async fn organizations_of(
        &self,
        account: AccountId,
    ) -> Result<Vec<OrganizationId>, StorageError> {
        let mine = ListMyOrganizations::new(&self.organizations)
            .execute(IdentityAccountId::new(account.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        let works = mine.into_iter().filter(|one| !one.expelled);
        Ok(works
            .map(|one| OrganizationId::new(one.id.as_id()))
            .collect())
    }

    async fn project_key(
        &self,
        account: AccountId,
        organization: OrganizationId,
        project: ProjectId,
    ) -> Result<Option<String>, StorageError> {
        let (organization, project) = issues_place(organization, project);
        let answer = self
            .access
            .permission(
                IssuesAccountId::new(account.as_id()),
                organization,
                project,
                IssueAction::View,
            )
            .await
            .map_err(|error| failed(error.message))?;
        Ok(match answer {
            ProjectPermission::Allowed { key } => Some(key.as_str().to_owned()),
            ProjectPermission::NotAllowed | ProjectPermission::NotFound => None,
        })
    }

    async fn issue(&self, activity: &Activity) -> Result<Option<IssueNow>, StorageError> {
        let (organization, project) = issues_place(activity.organization_id, activity.project_id);
        let text = match activity.what {
            What::Created => IssueText::Description,
            What::Commented { comment } => {
                IssueText::Comment(IssuesCommentId::new(comment.as_id()))
            }
            What::Assigned { .. } | What::Attached | What::StatusChanged { .. } | What::Deleted => {
                IssueText::None
            }
        };
        let found = DescribeIssue::new(&self.issues)
            .execute(
                organization,
                project,
                IssuesIssueId::new(activity.issue_id.as_id()),
                text,
            )
            .await
            .map_err(|error| failed(error.message))?;
        Ok(found.map(|issue| IssueNow {
            number: issue.number,
            title: issue.title,
            assignee: issue
                .assignee
                .map(|account| AccountId::new(account.as_id())),
            watchers: issue
                .watchers
                .iter()
                .map(|account| AccountId::new(account.as_id()))
                .collect(),
            text: issue.text,
        }))
    }

    async fn follow(&self, account: AccountId, activity: &Activity) -> Result<(), StorageError> {
        let (organization, project) = issues_place(activity.organization_id, activity.project_id);
        let answer = WatchIssue::new(
            &self.issues,
            &self.access,
            &self.events,
            &self.clock,
            &self.ids,
        )
        .execute(
            IssuesAccountId::new(account.as_id()),
            organization,
            project,
            IssuesIssueId::new(activity.issue_id.as_id()),
        )
        .await;
        match answer {
            Ok(())
            | Err(
                WatchIssueError::NotAllowed
                | WatchIssueError::NotFound
                | WatchIssueError::IssueNotFound,
            ) => Ok(()),
            Err(WatchIssueError::Storage(error)) => Err(failed(error.message)),
        }
    }

    async fn account_named(&self, username: &str) -> Result<Option<AccountId>, StorageError> {
        // What nobody can be called, nobody is.
        let Ok(username) = Username::new(username) else {
            return Ok(None);
        };
        let found = self
            .accounts
            .find_by_username(&username)
            .await
            .map_err(|error| failed(error.message))?;
        Ok(found.map(|account| AccountId::new(account.id().as_id())))
    }

    async fn username(&self, account: AccountId) -> Result<Option<String>, StorageError> {
        let found = self
            .accounts
            .find_by_id(IdentityAccountId::new(account.as_id()))
            .await
            .map_err(|error| failed(error.message))?;
        Ok(found.map(|account| account.username().as_str().to_owned()))
    }
}

/// The plugin's subscription to what happens to the issues. The migration
/// `0036_notification` names it too, for the events before it.
pub const ISSUE_NOTIFICATIONS: Subscription = Subscription {
    name: "notifications.issues",
    kinds: &[
        "IssueCreated",
        "IssueFieldChanged",
        "IssueTransitioned",
        "CommentAdded",
        "AttachmentAdded",
        "IssueDeleted",
    ],
};

/// The subscriber [`ISSUE_NOTIFICATIONS`]: tells the plugin what happened to
/// each issue ([`NotifyActivity`]). Repeating it changes nothing (D29).
#[derive(Debug)]
pub struct IssueNotificationsReaction<R, K, C, G> {
    notifications: R,
    core: K,
    clock: C,
    ids: G,
}

impl<R, K, C, G> IssueNotificationsReaction<R, K, C, G> {
    pub fn new(notifications: R, core: K, clock: C, ids: G) -> Self {
        Self {
            notifications,
            core,
            clock,
            ids,
        }
    }
}

/// What the event means to the plugin; nothing for most changes.
fn what_happened(event: &IssueEvent) -> Option<What> {
    match event {
        IssueEvent::IssueCreated { .. } => Some(What::Created),
        IssueEvent::IssueFieldChanged {
            field: IssueField::Assignee,
            new_value: Some(account),
            ..
        } => account.parse::<Id>().ok().map(|id| What::Assigned {
            to: AccountId::new(id),
        }),
        IssueEvent::IssueTransitioned { to_status_name, .. } => Some(What::StatusChanged {
            to: to_status_name.clone(),
        }),
        IssueEvent::CommentAdded { comment_id, .. } => Some(What::Commented {
            comment: CommentId::new(comment_id.as_id()),
        }),
        IssueEvent::AttachmentAdded { .. } => Some(What::Attached),
        IssueEvent::IssueDeleted { .. } => Some(What::Deleted),
        IssueEvent::IssueFieldChanged { .. }
        | IssueEvent::IssueRanked { .. }
        | IssueEvent::AttachmentRemoved { .. }
        | IssueEvent::IssueWatched { .. }
        | IssueEvent::IssueUnwatched { .. } => None,
    }
}

impl<R, K, C, G> EventHandler<IssueEvent> for IssueNotificationsReaction<R, K, C, G>
where
    R: NotificationRepository + Sync,
    K: Core + Sync,
    C: Clock + Sync,
    G: IdGenerator + Sync,
{
    fn subscription(&self) -> Subscription {
        ISSUE_NOTIFICATIONS
    }

    async fn handle(&self, event: &IssueEvent) -> Result<(), HandlerError> {
        let Some(what) = what_happened(event) else {
            return Ok(());
        };
        let activity = Activity {
            event_id: event.id(),
            organization_id: OrganizationId::new(event.organization_id().as_id()),
            project_id: ProjectId::new(event.project_id().as_id()),
            issue_id: IssueId::new(event.issue_id().as_id()),
            actor_id: AccountId::new(event.actor().as_id()),
            occurred_at: event.occurred_at(),
            what,
        };
        NotifyActivity::new(&self.notifications, &self.core, &self.clock, &self.ids)
            .execute(&activity)
            .await
            .map_err(|error| HandlerError {
                message: format!(
                    "{} {}: storage failed: {}",
                    event.name(),
                    event.id(),
                    error.message
                ),
            })
    }
}
