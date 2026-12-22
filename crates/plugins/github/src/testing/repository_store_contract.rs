//! What every [`RepositoryStore`] must do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{RepositoryStore, SyncResult};
use crate::domain::{
    AccountId, Checks, Link, LinkKind, OrganizationId, Problem, ProjectId, PullState, PullStatus,
    Repository, RepositoryConnected, RepositoryDisconnected, RepositoryId, RepositoryName, Review,
    SealedToken,
};

fn at(millis: i64) -> Timestamp {
    Timestamp::from_unix_millis(millis).unwrap()
}

fn id() -> Id {
    Id::new_v7(Timestamp::UNIX_EPOCH)
}

fn link(kind: LinkKind, external_id: &str, issue_number: u32) -> Link {
    Link {
        kind,
        external_id: external_id.to_owned(),
        issue_number,
        title: format!("TIE-{issue_number} {external_id}"),
        url: format!("https://github.com/acme/tienda/{external_id}"),
        author: Some("luis".to_owned()),
        updated_at: Some(at(500)),
    }
}

/// `account` and `organization` exist.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    pub account: AccountId,
    pub organization: OrganizationId,
}

impl Place {
    fn connected(
        self,
        project: ProjectId,
        name: &str,
        token: &str,
        millis: i64,
    ) -> RepositoryConnected {
        RepositoryConnected {
            event_id: id(),
            repository: Repository {
                id: RepositoryId::new(id()),
                organization_id: self.organization,
                project_id: project,
                name: RepositoryName::parse(name).unwrap(),
                token: SealedToken::from_text(token.to_owned()),
                connected_by: self.account,
                connected_at: at(millis),
                synced_at: None,
                problem: None,
            },
            account_id: self.account,
            occurred_at: at(millis),
        }
    }
}

pub async fn repositories_are_connected_once_and_disconnected<R: RepositoryStore>(
    store: &R,
    place: Place,
) {
    let [project, other] = [ProjectId::new(id()), ProjectId::new(id())];
    let shop = place.connected(project, "acme/Tienda", "one", 1_000);
    assert_eq!(store.connect(&shop).await.unwrap(), shop.repository);
    let api = place.connected(project, "acme/api", "two", 1_000);
    store.connect(&api).await.unwrap();
    let elsewhere = place.connected(other, "acme/tienda", "three", 1_000);
    store.connect(&elsewhere).await.unwrap();
    assert_eq!(
        store.of_project(project).await.unwrap(),
        [api.repository.clone(), shop.repository.clone()]
    );

    // Its links and its problem.
    let result = SyncResult {
        synced_at: Some(at(1_500)),
        problem: Some(Problem::RateLimited),
        next_sync_at: at(9_000),
        gone: Vec::new(),
        changed: vec![link(LinkKind::Branch, "TIE-1", 1)],
    };
    assert!(store.finish_sync(&shop.repository, &result).await.unwrap());

    // Again, with another token: it is the same one, without its problem.
    let again = place.connected(project, "ACME/tienda", "four", 2_000);
    let stored = store.connect(&again).await.unwrap();
    let expected = Repository {
        id: shop.repository.id,
        synced_at: Some(at(1_500)),
        ..again.repository.clone()
    };
    assert_eq!(stored, expected);
    assert_eq!(stored.name.to_string(), "ACME/tienda");
    assert_eq!(store.links(stored.id).await.unwrap().len(), 1);
    // And it is due at once.
    let due = store.take_due(at(2_000), at(3_000)).await.unwrap();
    assert!(due.is_some());

    // What was asked with the token it had is of another time.
    assert!(!store.finish_sync(&shop.repository, &result).await.unwrap());

    let gone = RepositoryDisconnected {
        event_id: id(),
        repository: stored.clone(),
        account_id: place.account,
        occurred_at: at(3_000),
    };
    assert!(store.disconnect(&gone).await.unwrap());
    let twice = RepositoryDisconnected {
        event_id: id(),
        ..gone
    };
    assert!(!store.disconnect(&twice).await.unwrap());
    assert!(!store.finish_sync(&stored, &result).await.unwrap());
    assert_eq!(store.links_of_issue(project, 1).await.unwrap(), []);
    assert_eq!(
        store.of_project(project).await.unwrap(),
        vec![api.repository.clone()]
    );
    assert_eq!(store.of_project(other).await.unwrap().len(), 1);

    for repository in [&api.repository, &elsewhere.repository] {
        store.forget(repository.id).await.unwrap();
    }
    assert_eq!(store.of_project(project).await.unwrap(), []);
    assert_eq!(store.of_project(other).await.unwrap(), []);
}

pub async fn links_are_stored_replaced_and_removed<R: RepositoryStore>(store: &R, place: Place) {
    let project = ProjectId::new(id());
    let shop = place.connected(project, "acme/tienda", "one", 1_000);
    store.connect(&shop).await.unwrap();
    let api = place.connected(project, "acme/api", "two", 1_000);
    store.connect(&api).await.unwrap();

    let pull = |state, checks, review| {
        link(
            LinkKind::Pull(PullStatus {
                state,
                checks,
                review,
            }),
            "7",
            12,
        )
    };
    let open = pull(PullState::Open, None, None);
    let branch = Link {
        author: None,
        updated_at: None,
        ..link(LinkKind::Branch, "tie-12-a", 12)
    };
    let commit = link(LinkKind::Commit, "abc", 12);
    let both = link(LinkKind::Commit, "abc", 13);
    let mut result = SyncResult {
        synced_at: Some(at(1_100)),
        problem: None,
        next_sync_at: at(2_000),
        gone: Vec::new(),
        changed: vec![open.clone(), branch.clone(), commit.clone(), both.clone()],
    };
    assert!(store.finish_sync(&shop.repository, &result).await.unwrap());
    assert!(store.finish_sync(&api.repository, &result).await.unwrap());

    let merged = pull(
        PullState::Merged,
        Some(Checks::Failure),
        Some(Review::ChangesRequested),
    );
    result.synced_at = None;
    result.problem = Some(Problem::Unreachable);
    result.gone = vec![branch.key()];
    result.changed = vec![merged.clone()];
    assert!(store.finish_sync(&shop.repository, &result).await.unwrap());

    let sorted = |mut links: Vec<Link>| {
        links.sort_by_key(Link::key);
        links
    };
    assert_eq!(
        sorted(store.links(shop.repository.id).await.unwrap()),
        sorted(vec![merged.clone(), commit.clone(), both.clone()])
    );
    let found = store.links_of_issue(project, 12).await.unwrap();
    let of = |name: &str| {
        let links = found
            .iter()
            .filter(|(repository, _)| repository.to_string() == name);
        sorted(links.map(|(_, link)| link.clone()).collect())
    };
    assert_eq!(of("acme/tienda"), sorted(vec![merged, commit.clone()]));
    assert_eq!(of("acme/api"), sorted(vec![open, branch, commit]));
    assert_eq!(found.len(), 5);
    let stored = store.of_project(project).await.unwrap();
    let shop_now = stored
        .iter()
        .find(|known| known.id == shop.repository.id)
        .unwrap();
    assert_eq!(shop_now.synced_at, Some(at(1_100)));
    assert_eq!(shop_now.problem, Some(Problem::Unreachable));
    for repository in [&shop.repository, &api.repository] {
        store.forget(repository.id).await.unwrap();
    }
}

/// No other repository is stored.
pub async fn a_repository_is_taken_once_when_it_is_due<R: RepositoryStore>(
    store: &R,
    place: Place,
) {
    let project = ProjectId::new(id());
    let first = place.connected(project, "acme/first", "one", 1_000);
    let second = place.connected(project, "acme/second", "two", 2_000);
    for event in [&second, &first] {
        store.connect(event).await.unwrap();
    }
    let due = async |now, until| store.take_due(at(now), at(until)).await.unwrap();
    assert_eq!(due(999, 5_000).await, None);
    // The one that waits the longest first, and only once.
    assert_eq!(due(2_000, 5_000).await, Some(first.repository.clone()));
    assert_eq!(due(2_000, 5_000).await, Some(second.repository.clone()));
    assert_eq!(due(4_999, 9_000).await, None);
    // Nobody finished: another takes them.
    assert!(due(5_000, 9_000).await.is_some());

    // On request, at any time.
    let taken = store.take(first.repository.id, at(20_000)).await.unwrap();
    assert_eq!(taken, Some(first.repository.clone()));
    let unknown = RepositoryId::new(id());
    assert_eq!(store.take(unknown, at(20_000)).await.unwrap(), None);
    for repository in [&first.repository, &second.repository] {
        store.forget(repository.id).await.unwrap();
    }
}
