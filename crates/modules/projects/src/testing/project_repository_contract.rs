//! Contract of [`ProjectRepository`]: what every adapter must do, whatever
//! its storage.
//!
//! Each function is one case and expects an **empty** storage. Projects
//! belong to organizations and memberships to accounts, which the identity
//! module stores: the cases take `organization_with_member`, a function of
//! the test that stores a new organization with one member, however its
//! storage does it, and returns both identifiers. The cases with two
//! operations "at the same time" start both before awaiting either, so an
//! adapter that checks and saves in two steps fails.
//!
//! The port has no way to read events back, so the cases about events take
//! `stored_event_ids`: a function of the test that reads, straight from the
//! storage, the identifiers of every event stored so far.

use ceiba_kernel::{Id, Timestamp};

use crate::application::ports::{CreateProjectOutcome, ProjectRepository};
use crate::domain::{
    AccountId, Membership, OrganizationId, Project, ProjectEvent, ProjectId, ProjectKey,
    ProjectName, ProjectTemplate, Role,
};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-13T10:00:00.123Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

/// Everything creating a project stores, not saved yet.
struct Creation {
    project: Project,
    admin: Membership,
    event: ProjectEvent,
}

fn creation(organization: OrganizationId, creator: AccountId, key: &str, name: &str) -> Creation {
    let (project, admin, event) = Project::create(
        ProjectId::new(new_id()),
        new_id(),
        organization,
        ProjectKey::new(key).unwrap(),
        ProjectName::new(name).unwrap(),
        ProjectTemplate::Scrum,
        creator,
        now(),
    );
    Creation {
        project,
        admin,
        event,
    }
}

async fn save<R: ProjectRepository>(repository: &R, creation: &Creation) -> CreateProjectOutcome {
    repository
        .save_new(
            &creation.project,
            &creation.admin,
            std::slice::from_ref(&creation.event),
        )
        .await
        .unwrap()
}

pub async fn an_empty_repository_has_no_projects<R: ProjectRepository>(repository: &R) {
    let organization = OrganizationId::new(new_id());
    let project = ProjectId::new(new_id());
    assert_eq!(repository.find_by_id(project).await.unwrap(), None);
    let key = ProjectKey::new("APP").unwrap();
    assert_eq!(
        repository.find_by_key(organization, &key).await.unwrap(),
        None
    );
    let account = AccountId::new(new_id());
    assert_eq!(
        repository.find_membership(project, account).await.unwrap(),
        None
    );
    assert_eq!(repository.find_memberships(project).await.unwrap(), vec![]);
}

pub async fn a_new_project_is_read_back_with_its_admin<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");

    assert_eq!(
        save(repository, &created).await,
        CreateProjectOutcome::Saved
    );

    let by_id = repository.find_by_id(created.project.id()).await.unwrap();
    assert_eq!(by_id.as_ref(), Some(&created.project));
    let key = ProjectKey::new("APP").unwrap();
    let by_key = repository.find_by_key(organization, &key).await.unwrap();
    assert_eq!(by_key.as_ref(), Some(&created.project));
    let project = by_id.unwrap();
    assert_eq!(project.name().as_str(), "Aplicación móvil");
    assert_eq!(project.template(), ProjectTemplate::Scrum);
    assert_eq!(project.next_issue_number(), 1);
    assert_eq!(project.created_at(), now());

    let membership = repository
        .find_membership(project.id(), creator)
        .await
        .unwrap();
    assert_eq!(membership.as_ref(), Some(&created.admin));
    assert_eq!(membership.unwrap().role(), Role::Admin);
    assert_eq!(
        repository.find_memberships(project.id()).await.unwrap(),
        vec![created.admin]
    );
}

pub async fn a_new_project_is_stored_with_its_events<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");

    assert_eq!(
        save(repository, &created).await,
        CreateProjectOutcome::Saved
    );

    assert_eq!(stored_event_ids().await, vec![created.event.id()]);
}

pub async fn a_key_taken_in_the_organization_stores_nothing<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let first = creation(organization, creator, "APP", "Aplicación móvil");
    assert_eq!(save(repository, &first).await, CreateProjectOutcome::Saved);

    let second = creation(organization, creator, "APP", "Otra aplicación");
    assert_eq!(
        save(repository, &second).await,
        CreateProjectOutcome::KeyTaken
    );

    assert_eq!(
        repository.find_by_id(second.project.id()).await.unwrap(),
        None
    );
    assert_eq!(
        repository
            .find_memberships(second.project.id())
            .await
            .unwrap(),
        vec![]
    );
    let key = ProjectKey::new("APP").unwrap();
    let stored = repository.find_by_key(organization, &key).await.unwrap();
    assert_eq!(stored, Some(first.project));
    assert_eq!(stored_event_ids().await, vec![first.event.id()]);
}

pub async fn another_organization_may_have_the_same_key<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
) {
    let (acme, ana) = organization_with_member().await;
    let (globex, pedro) = organization_with_member().await;
    let in_acme = creation(acme, ana, "APP", "Aplicación de Acme");
    let in_globex = creation(globex, pedro, "APP", "Aplicación de Globex");

    assert_eq!(
        save(repository, &in_acme).await,
        CreateProjectOutcome::Saved
    );
    assert_eq!(
        save(repository, &in_globex).await,
        CreateProjectOutcome::Saved
    );

    let key = ProjectKey::new("APP").unwrap();
    assert_eq!(
        repository.find_by_key(acme, &key).await.unwrap(),
        Some(in_acme.project)
    );
    assert_eq!(
        repository.find_by_key(globex, &key).await.unwrap(),
        Some(in_globex.project)
    );
}

pub async fn of_two_projects_saved_at_once_with_one_key_only_one_is_saved<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let first = creation(organization, creator, "APP", "Una");
    let second = creation(organization, creator, "APP", "Otra");

    let (one, other) = futures::join!(save(repository, &first), save(repository, &second));

    let mut outcomes = vec![one, other];
    outcomes.sort_by_key(|outcome| *outcome == CreateProjectOutcome::KeyTaken);
    assert_eq!(
        outcomes,
        vec![CreateProjectOutcome::Saved, CreateProjectOutcome::KeyTaken]
    );
    let saved = if one == CreateProjectOutcome::Saved {
        &first
    } else {
        &second
    };
    let key = ProjectKey::new("APP").unwrap();
    assert_eq!(
        repository.find_by_key(organization, &key).await.unwrap(),
        Some(saved.project.clone())
    );
    assert_eq!(stored_event_ids().await, vec![saved.event.id()]);
}

pub async fn a_membership_of_another_project_is_an_error<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let one = creation(organization, creator, "APP", "Una");
    let other = creation(organization, creator, "OTRA", "Otra");

    let result = repository
        .save_new(&one.project, &other.admin, std::slice::from_ref(&one.event))
        .await;

    assert!(result.is_err());
    assert_eq!(repository.find_by_id(one.project.id()).await.unwrap(), None);
    assert_eq!(stored_event_ids().await, vec![]);
}

/// The projects found for a member, sorted by key, with the membership.
async fn projects_of<R: ProjectRepository>(
    repository: &R,
    organization: OrganizationId,
    account: AccountId,
) -> Vec<(Project, Membership)> {
    let mut found = repository
        .find_projects_of_member(organization, account)
        .await
        .unwrap();
    found.sort_by(|(one, _), (other, _)| one.key().as_str().cmp(other.key().as_str()));
    found
}

pub async fn the_projects_of_a_member_are_found_with_its_membership<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
) {
    let (acme, ana) = organization_with_member().await;
    let (globex, luis) = organization_with_member().await;
    let web = creation(acme, ana, "WEB", "Web corporativa");
    let app = creation(acme, ana, "APP", "Aplicación móvil");
    let api = creation(acme, luis, "API", "API pública");
    let in_globex = creation(globex, ana, "GLX", "Proyecto de Globex");
    for created in [&web, &app, &api, &in_globex] {
        assert_eq!(save(repository, created).await, CreateProjectOutcome::Saved);
    }

    assert_eq!(
        projects_of(repository, acme, ana).await,
        vec![(app.project, app.admin), (web.project, web.admin),]
    );
    assert_eq!(
        projects_of(repository, acme, luis).await,
        vec![(api.project, api.admin)]
    );
    assert_eq!(
        projects_of(repository, globex, ana).await,
        vec![(in_globex.project, in_globex.admin)]
    );
    assert_eq!(projects_of(repository, globex, luis).await, vec![]);
}
