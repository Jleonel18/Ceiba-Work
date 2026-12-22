//! What every [`NotificationRepository`] must do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::NotificationRepository;
use crate::domain::{
    AccountId, IssueId, Notification, NotificationId, OrganizationId, ProjectId, Reason,
};

/// `recipient` and `organization` exist, and `events` are three stored
/// events.
pub async fn notifications_are_kept_once_read_and_forgotten<R: NotificationRepository>(
    notifications: &R,
    recipient: AccountId,
    organization: OrganizationId,
    events: [Id; 3],
) {
    let at = |millis| Timestamp::from_unix_millis(millis).unwrap();
    let id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    let [first_issue, second_issue] = [IssueId::new(id()), IssueId::new(id())];
    let new = |event_id, issue_id, reason, millis| Notification {
        id: NotificationId::new(id()),
        recipient_id: recipient,
        event_id,
        organization_id: organization,
        project_id: ProjectId::new(id()),
        issue_id,
        issue_number: 7,
        issue_title: "Pagar con tarjeta".to_owned(),
        actor_name: "luis".to_owned(),
        reason,
        occurred_at: at(millis),
        read_at: None,
    };
    let moved = Reason::StatusChanged {
        to: "Listo".to_owned(),
    };
    let first = new(events[0], first_issue, Reason::Assigned, 1_000);
    let second = new(events[1], second_issue, moved, 2_000);
    let third = new(events[2], first_issue, Reason::Mentioned, 3_000);
    let all = [first.clone(), second.clone(), third.clone()];
    notifications.add(&all).await.unwrap();
    // The same event again, with another identifier: nothing changes.
    let again = new(events[0], first_issue, Reason::Commented, 9_000);
    notifications.add(&[again]).await.unwrap();

    let latest = |limit| notifications.latest(recipient, organization, limit);
    assert_eq!(
        latest(10).await.unwrap(),
        [third.clone(), second.clone(), first.clone()]
    );
    assert_eq!(latest(2).await.unwrap(), [third.clone(), second.clone()]);
    // Nobody else sees them, nor in another organization.
    let other = AccountId::new(id());
    let elsewhere = OrganizationId::new(id());
    let seen = notifications.latest(other, organization, 10).await;
    assert_eq!(seen.unwrap(), []);
    let seen = notifications.latest(recipient, elsewhere, 10).await;
    assert_eq!(seen.unwrap(), []);

    // Nor marks them.
    let ids = [first.id, third.id];
    for (who, place) in [(other, organization), (recipient, elsewhere)] {
        notifications
            .mark_read(who, place, &ids, at(4_000))
            .await
            .unwrap();
    }
    assert_eq!(latest(10).await.unwrap()[0].read_at, None);
    for millis in [5_000, 6_000] {
        notifications
            .mark_read(recipient, organization, &ids, at(millis))
            .await
            .unwrap();
    }
    let read: Vec<_> = latest(10).await.unwrap();
    let read: Vec<_> = read.iter().map(|known| known.read_at).collect();
    assert_eq!(read, [Some(at(5_000)), None, Some(at(5_000))]);

    notifications.forget_issue(first_issue).await.unwrap();
    assert_eq!(latest(10).await.unwrap(), [second]);
}
