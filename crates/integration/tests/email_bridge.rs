//! The email plugin sends nothing to whoever deactivated their account
//! (E1-10, D103), over identity's use cases.

#![allow(clippy::unwrap_used)]

use ceiba_email::application::{Outcome, SendDue};
use ceiba_email::testing::{FakeMailer, InMemoryPreferenceRepository};
use ceiba_identity::application::ports::{
    AccountRepository, FoundingOutcome, OrganizationRepository, RegisterMemberOutcome, SaveOutcome,
};
use ceiba_identity::domain::{
    Account, AccountId, Email, Organization, OrganizationId, OrganizationName, PasswordHash,
    TeamCode, Username,
};
use ceiba_identity::testing::InMemoryAccountRepository;
use ceiba_integration::EmailCore;
use ceiba_kernel::{Clock, Id, Timestamp};
use ceiba_notifications::application::ports::{
    Core as BellCore, NotificationRepository, StorageError,
};
use ceiba_notifications::domain::{self as bell, IssueNow, Notification, NotificationId, Reason};
use ceiba_notifications::testing::InMemoryNotificationRepository;
use ceiba_plugins::application::ports::PluginChoiceRepository;
use ceiba_plugins::domain::{self as plugins, Plugin, PluginChoice, Selection, WorkspaceUse};
use ceiba_plugins::testing::InMemoryPluginChoiceRepository;
use futures::executor::block_on;

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-12-30T10:00:00Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

#[derive(Debug, Clone, Copy)]
struct StoppedClock;

impl Clock for StoppedClock {
    fn now(&self) -> Timestamp {
        now()
    }
}

/// A bell that shows everything to everybody, so what stops an email is
/// the bridge and nothing else.
#[derive(Debug, Clone, Copy)]
struct OpenBell;

impl BellCore for OpenBell {
    async fn is_chosen(&self, _: bell::OrganizationId) -> Result<bool, StorageError> {
        Ok(true)
    }

    async fn is_on(
        &self,
        _: bell::OrganizationId,
        _: bell::ProjectId,
    ) -> Result<bool, StorageError> {
        Ok(true)
    }

    async fn organizations_of(
        &self,
        _: bell::AccountId,
    ) -> Result<Vec<bell::OrganizationId>, StorageError> {
        Ok(Vec::new())
    }

    async fn belongs(
        &self,
        _: bell::AccountId,
        _: bell::OrganizationId,
    ) -> Result<bool, StorageError> {
        Ok(true)
    }

    async fn project_key(
        &self,
        _: bell::AccountId,
        _: bell::OrganizationId,
        _: bell::ProjectId,
    ) -> Result<Option<String>, StorageError> {
        Ok(Some("APP".to_owned()))
    }

    async fn issue(&self, _: &bell::Activity) -> Result<Option<IssueNow>, StorageError> {
        Ok(None)
    }

    async fn follow(&self, _: bell::AccountId, _: &bell::Activity) -> Result<(), StorageError> {
        Ok(())
    }

    async fn account_named(&self, _: &str) -> Result<Option<bell::AccountId>, StorageError> {
        Ok(None)
    }

    async fn username(&self, _: bell::AccountId) -> Result<Option<String>, StorageError> {
        Ok(None)
    }
}

fn register(username: &str) -> (Account, ceiba_identity::domain::IdentityEvent) {
    Account::register(
        AccountId::new(new_id()),
        new_id(),
        Username::new(username).unwrap(),
        Email::new(&format!("{username}@ejemplo.com")).unwrap(),
        PasswordHash::new("hash"),
        now(),
    )
}

/// Luis, a member of an organization that sends emails, with something
/// unread that is due: whether he deactivated his account or not.
async fn send_to_luis(deactivated: bool) -> (Outcome, usize) {
    let accounts = InMemoryAccountRepository::default();
    let organizations = accounts.organizations();
    let (ana, _) = register("ana");
    let (organization, owner, _) = Organization::found(
        OrganizationId::new(new_id()),
        new_id(),
        OrganizationName::new("Acme").unwrap(),
        TeamCode::parse("BBBB-CCCC-DDDD").unwrap(),
        ana.id(),
        now(),
    );
    let outcome = organizations
        .save_founding(&ana, &organization, &owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, FoundingOutcome::Saved);
    let (mut luis, _) = register("luis");
    let (member, _) = organization
        .admit_with_code(organization.team_code(), luis.id(), new_id(), now())
        .unwrap();
    let outcome = organizations
        .register_member(&luis, &member, organization.team_code(), &[])
        .await
        .unwrap();
    assert_eq!(outcome, RegisterMemberOutcome::Saved);
    if deactivated {
        let mut memberships = [member];
        let event = luis.deactivate(new_id(), &mut memberships, now()).unwrap();
        let outcome = accounts
            .save_activation(&luis, &memberships, &[event])
            .await
            .unwrap();
        assert_eq!(outcome, SaveOutcome::Saved);
    }

    let choices = InMemoryPluginChoiceRepository::new();
    let (choice, event) = PluginChoice::first(
        plugins::OrganizationId::new(organization.id().as_id()),
        Selection::new(WorkspaceUse::Team, [Plugin::Notifications, Plugin::Email]).unwrap(),
        plugins::AccountId::new(ana.id().as_id()),
        new_id(),
        now(),
    );
    choices.save(&choice, &event).await.unwrap();

    let notifications = InMemoryNotificationRepository::default();
    let told = Notification {
        id: NotificationId::new(new_id()),
        recipient_id: bell::AccountId::new(luis.id().as_id()),
        event_id: new_id(),
        organization_id: bell::OrganizationId::new(organization.id().as_id()),
        project_id: bell::ProjectId::new(new_id()),
        issue_id: bell::IssueId::new(new_id()),
        issue_number: 1,
        issue_title: "Diseñar el tablero".to_owned(),
        actor_name: "ana".to_owned(),
        reason: Reason::Assigned,
        occurred_at: now(),
        read_at: None,
    };
    notifications.add(&[told], now()).await.unwrap();

    let mailer = FakeMailer::default();
    let outcome = SendDue {
        preferences: &InMemoryPreferenceRepository::default(),
        core: &EmailCore {
            accounts: accounts.clone(),
            organizations,
            choices,
            notifications,
            bell: OpenBell,
            clock: StoppedClock,
        },
        mailer: &mailer,
        clock: &StoppedClock,
        public_url: "https://ceiba.ejemplo.com",
    }
    .execute()
    .await
    .unwrap();
    let sent = mailer.sent().len();
    (outcome, sent)
}

#[test]
fn whoever_deactivated_their_account_gets_no_email() {
    block_on(async {
        assert_eq!(send_to_luis(false).await, (Outcome::Sent, 1));
        assert_eq!(send_to_luis(true).await, (Outcome::Skipped, 0));
    });
}
