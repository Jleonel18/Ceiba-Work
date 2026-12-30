//! Contract of [`ProjectRepository`]: what every adapter must do, whatever
//! its storage.
//!
//! Each function is one case and expects an **empty** storage. Projects
//! belong to organizations and memberships to accounts, which the identity
//! module stores: the cases take `organization_with_member`, a function of
//! the test that stores a new organization with one member, however its
//! storage does it, and returns both identifiers. The cases about the
//! members also take `member_of`, which stores a new account of an
//! organization the same way. Whether an account may work in an
//! organization is this module's own copy (D25), which the cases store
//! through the port itself. The cases with two operations "at the same
//! time" start both before awaiting either, so an adapter that checks and
//! saves in two steps fails.
//!
//! The port has no way to read events back, so the cases about events take
//! `stored_event_ids`: a function of the test that reads, straight from the
//! storage, the identifiers of every event stored so far.

use ceiba_kernel::{Id, Language, Timestamp};

use crate::application::ports::{
    CreateProjectOutcome, DeleteProjectOutcome, ProjectRepository, SaveCodeOutcome,
    SaveDetailsOutcome, SaveMembersOutcome,
};
use crate::domain::{
    AccountId, MembersUpdate, Membership, OrganizationId, OrganizationStanding, Project,
    ProjectCode, ProjectDescription, ProjectDetails, ProjectEvent, ProjectId, ProjectKey,
    ProjectName, ProjectRules, ProjectTemplate, Role,
};

/// An instant with milliseconds, to catch a storage that drops them.
fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-13T10:00:00.123Z").unwrap()
}

/// A later instant, for the changes of the members.
fn later() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-14T10:00:00.456Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

/// A new project code (E3-5), from the random bits of a new identifier.
fn new_code() -> ProjectCode {
    let hex: String = new_id().to_string().replace('-', "");
    let mut bytes = [0_u8; ProjectCode::LENGTH];
    for (index, byte) in bytes.iter_mut().enumerate() {
        let start = hex.len() - 2 * (ProjectCode::LENGTH - index);
        *byte = u8::from_str_radix(&hex[start..start + 2], 16).unwrap();
    }
    ProjectCode::from_entropy(bytes)
}

/// Everything creating a project stores, not saved yet.
struct Creation {
    project: Project,
    admin: Membership,
    event: ProjectEvent,
}

/// The admission of every account the cases admit in an organization, and
/// the version of their first standing.
const FIRST: u32 = 1;

/// A project created by `creator`, admin within its first admission.
fn creation(organization: OrganizationId, creator: AccountId, key: &str, name: &str) -> Creation {
    creation_from(organization, creator, key, name, ProjectTemplate::Scrum)
}

/// The same, from `template` (E2-7).
fn creation_from(
    organization: OrganizationId,
    creator: AccountId,
    key: &str,
    name: &str,
    template: ProjectTemplate,
) -> Creation {
    let (project, admin, event) = Project::create(
        ProjectId::new(new_id()),
        new_id(),
        organization,
        ProjectKey::new(key).unwrap(),
        ProjectName::new(name).unwrap(),
        template,
        Language::Spanish,
        new_code(),
        creator,
        FIRST,
        now(),
    );
    Creation {
        project,
        admin,
        event,
    }
}

/// Stores, as this module's copy, that `account` may work in
/// `organization` (`true`) or may not, since `version` and within the
/// admission that began at `admission`.
async fn standing<R: ProjectRepository>(
    repository: &R,
    organization: OrganizationId,
    account: AccountId,
    may_work: bool,
    version: u32,
    admission: u32,
) -> OrganizationStanding {
    let standing = OrganizationStanding::new(organization, account, may_work, version, admission);
    repository.save_standing(&standing).await.unwrap();
    standing
}

/// Stores that `account` may work in `organization` within its first
/// admission, as when it joins.
async fn admitted<R: ProjectRepository>(
    repository: &R,
    organization: OrganizationId,
    account: AccountId,
) -> OrganizationStanding {
    standing(repository, organization, account, true, FIRST, FIRST).await
}

/// Saves the creation, with the creator admitted in the organization.
async fn save<R: ProjectRepository>(repository: &R, creation: &Creation) -> CreateProjectOutcome {
    admitted(
        repository,
        creation.project.organization_id(),
        creation.admin.account_id(),
    )
    .await;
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
    assert_eq!(project.created_at(), now());
    // From the other templates too (E2-7).
    for (key, template) in [
        ("KAN", ProjectTemplate::Kanban),
        ("BUG", ProjectTemplate::BugTracking),
    ] {
        let other = creation_from(organization, creator, key, "Soporte", template);
        assert_eq!(save(repository, &other).await, CreateProjectOutcome::Saved);
        let stored = repository.find_by_id(other.project.id()).await.unwrap();
        assert_eq!(stored, Some(other.project));
    }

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

/// A project is never born without an admin (E3-3): a creator's membership
/// with another role is an error and stores nothing.
pub async fn a_project_whose_creator_is_no_admin_is_an_error<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    admitted(repository, organization, creator).await;

    for role in [Role::Member, Role::ReadOnly] {
        let admin = &created.admin;
        let not_admin = Membership::restore(
            admin.project_id(),
            admin.account_id(),
            role,
            admin.admission(),
            admin.revision(),
            admin.created_at(),
            admin.updated_at(),
        );
        let result = repository
            .save_new(
                &created.project,
                &not_admin,
                std::slice::from_ref(&created.event),
            )
            .await;
        assert!(result.is_err(), "{role:?}: {result:?}");
    }

    assert_eq!(
        repository.find_by_id(created.project.id()).await.unwrap(),
        None
    );
    assert_eq!(
        repository
            .find_membership(created.project.id(), creator)
            .await
            .unwrap(),
        None
    );
    assert_eq!(stored_event_ids().await, vec![]);
    // With its admin, it is saved.
    assert_eq!(
        save(repository, &created).await,
        CreateProjectOutcome::Saved
    );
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

/// Every project of an organization is found with all its memberships
/// (E3-4), those that no longer count too: the use case decides.
pub async fn the_projects_of_an_organization_are_found_with_their_members<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    another_member: impl AsyncFn(OrganizationId) -> AccountId,
) {
    let (acme, ana) = organization_with_member().await;
    let (globex, pedro) = organization_with_member().await;
    let luis = another_member(acme).await;
    let web = creation(acme, ana, "WEB", "Web corporativa");
    let api = creation(acme, luis, "API", "API pública");
    let in_globex = creation(globex, pedro, "GLX", "Proyecto de Globex");
    for created in [&web, &api, &in_globex] {
        assert_eq!(save(repository, created).await, CreateProjectOutcome::Saved);
    }
    let member = standing(repository, acme, luis, true, 2, 2).await;
    let (web_later, update) = adding(
        &web.project,
        std::slice::from_ref(&web.admin),
        &member,
        Role::ReadOnly,
    );
    assert_eq!(
        repository
            .save_members(&web_later, &update.changes, &update.events, None)
            .await
            .unwrap(),
        SaveMembersOutcome::Saved
    );
    // Luis is expelled: his memberships are still there.
    let expelled =
        OrganizationStanding::new(acme, luis, false, member.version() + 1, member.admission());
    repository.save_standing(&expelled).await.unwrap();

    let mut found = repository
        .find_projects_of_organization(acme)
        .await
        .unwrap();
    found.sort_by(|(one, _), (other, _)| one.key().as_str().cmp(other.key().as_str()));
    for (_, members) in &mut found {
        members.sort_by_key(Membership::account_id);
    }
    let mut web_members = vec![web.admin, update.changes[0].membership().clone()];
    web_members.sort_by_key(Membership::account_id);
    assert_eq!(
        found,
        vec![(api.project, vec![api.admin]), (web_later, web_members)]
    );

    let nowhere = OrganizationId::new(new_id());
    let none = repository.find_projects_of_organization(nowhere).await;
    assert_eq!(none.unwrap(), vec![]);
}

/// The stored events, sorted: the storage need not keep their order.
async fn sorted(stored_event_ids: &impl AsyncFn() -> Vec<Id>) -> Vec<Id> {
    let mut ids = stored_event_ids().await;
    ids.sort();
    ids
}

fn sorted_ids(mut ids: Vec<Id>) -> Vec<Id> {
    ids.sort();
    ids
}

/// The project, one members revision later, and what adding the account of
/// `standing` with `role` leaves to save.
fn adding(
    project: &Project,
    members: &[Membership],
    standing: &OrganizationStanding,
    role: Role,
) -> (Project, MembersUpdate) {
    let mut changed = project.clone();
    let admin = members[0].account_id();
    let update = changed
        .add_member(members, standing, role, admin, new_id, later())
        .unwrap();
    (changed, update)
}

/// The project, one members revision later, and what the admin (the first
/// of `members`) giving the account of `standing` `role` leaves to save.
/// `standings` are those of the admins.
fn changing_role(
    project: &Project,
    members: &[Membership],
    standings: &[OrganizationStanding],
    standing: &OrganizationStanding,
    role: Role,
) -> (Project, MembersUpdate) {
    let mut changed = project.clone();
    let admin = members[0].account_id();
    let update = changed
        .change_member_role(members, standings, standing, role, admin, new_id(), later())
        .unwrap();
    (changed, update)
}

/// Saves the update as a reaction does, with no actor to authorize.
async fn save_members<R: ProjectRepository>(
    repository: &R,
    project: &Project,
    update: &MembersUpdate,
) -> SaveMembersOutcome {
    save_members_by(repository, project, update, None).await
}

/// Saves the update as a person does, authorized with `authority`.
async fn save_members_by<R: ProjectRepository>(
    repository: &R,
    project: &Project,
    update: &MembersUpdate,
    authority: Option<&Membership>,
) -> SaveMembersOutcome {
    repository
        .save_members(project, &update.changes, &update.events, authority)
        .await
        .unwrap()
}

/// The memberships of the project, sorted by account.
async fn members_of<R: ProjectRepository>(repository: &R, project: ProjectId) -> Vec<Membership> {
    let mut found = repository.find_memberships(project).await.unwrap();
    found.sort_by_key(Membership::account_id);
    found
}

/// A new project of a new organization, stored, whose creator may work in
/// the organization; and the standing of another account that may work in
/// it too.
async fn project_with_member<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: &impl AsyncFn(OrganizationId) -> AccountId,
) -> (Creation, OrganizationStanding) {
    let (organization, creator) = organization_with_member().await;
    let member = member_of(organization).await;
    let member = admitted(repository, organization, member).await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    save(repository, &created).await;
    (created, member)
}

pub async fn a_creator_whose_membership_would_not_count_creates_nothing<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    let save_new = async || {
        repository
            .save_new(
                &created.project,
                &created.admin,
                std::slice::from_ref(&created.event),
            )
            .await
            .unwrap()
    };

    // Unknown to this module's copy.
    assert_eq!(save_new().await, CreateProjectOutcome::NotInOrganization);
    // Expelled.
    standing(repository, organization, creator, false, 2, FIRST).await;
    assert_eq!(save_new().await, CreateProjectOutcome::NotInOrganization);
    // Readmitted, so the admission it was granted in is over.
    standing(repository, organization, creator, true, 3, 3).await;
    assert_eq!(save_new().await, CreateProjectOutcome::NotInOrganization);

    assert_eq!(
        repository.find_by_id(created.project.id()).await.unwrap(),
        None
    );
    assert_eq!(sorted(&stored_event_ids).await, vec![]);
}

pub async fn a_standing_is_kept_only_when_newer<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
) {
    let (organization, luis) = organization_with_member().await;
    let (other_organization, pedro) = organization_with_member().await;
    assert_eq!(
        repository.find_standing(organization, luis).await.unwrap(),
        None
    );

    standing(repository, organization, luis, true, 1, 1).await;
    standing(repository, organization, luis, false, 2, 1).await;
    // Late answers: an older version, or the same one again.
    standing(repository, organization, luis, true, 1, 1).await;
    standing(repository, organization, luis, true, 2, 2).await;

    assert_eq!(
        repository.find_standing(organization, luis).await.unwrap(),
        Some(OrganizationStanding::new(organization, luis, false, 2, 1))
    );
    // Other accounts and organizations are apart.
    assert_eq!(
        repository
            .find_standing(other_organization, luis)
            .await
            .unwrap(),
        None
    );
    standing(repository, organization, pedro, true, 3, 3).await;
    assert_eq!(
        repository.find_standing(organization, pedro).await.unwrap(),
        Some(OrganizationStanding::new(organization, pedro, true, 3, 3))
    );
}

pub async fn a_change_of_the_members_is_read_back<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let marta = created.admin.account_id();

    // Someone added, by the admin, whose membership counts.
    let (project, update) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &luis,
        Role::ReadOnly,
    );
    assert_eq!(
        save_members_by(repository, &project, &update, Some(&created.admin)).await,
        SaveMembersOutcome::Saved
    );
    let added = update.changes[0].membership().clone();
    assert_eq!(added.admission(), FIRST);
    let stored = repository.find_by_id(project.id()).await.unwrap().unwrap();
    assert_eq!(stored, project);
    assert_eq!(stored.members_revision(), 2);
    assert_eq!(stored.revision(), 1);
    assert_eq!(stored.updated_at(), later());
    assert_eq!(
        repository
            .find_membership(project.id(), luis.account_id())
            .await
            .unwrap(),
        Some(added.clone())
    );

    // The only admin is expelled from the organization and the other member
    // becomes admin: someone revoked and someone with another role, in one
    // save.
    let expelled = standing(repository, organization, marta, false, 2, FIRST).await;
    let members = vec![created.admin.clone(), added.clone()];
    let mut succeeded = stored.clone();
    let update = succeeded
        .revoke_member(
            &members,
            &[expelled, luis],
            &expelled,
            &luis,
            luis.account_id(),
            new_id,
            later(),
        )
        .unwrap();
    assert_eq!(
        save_members(repository, &succeeded, &update).await,
        SaveMembersOutcome::Saved
    );
    let promoted = repository
        .find_membership(project.id(), luis.account_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(promoted.role(), Role::Admin);
    assert_eq!(promoted.revision(), 2);
    assert_eq!(promoted.admission(), FIRST);
    assert_eq!(promoted.created_at(), added.created_at());
    assert_eq!(
        repository
            .find_membership(project.id(), marta)
            .await
            .unwrap(),
        None
    );
    assert_eq!(members_of(repository, project.id()).await, vec![promoted]);
    let stored = repository.find_by_id(project.id()).await.unwrap().unwrap();
    assert_eq!(stored.members_revision(), 3);
    assert_eq!(projects_of(repository, organization, marta).await, vec![]);
}

pub async fn a_change_of_the_members_is_stored_with_its_events<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let (project, update) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &luis,
        Role::Member,
    );

    save_members(repository, &project, &update).await;

    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![created.event.id(), update.events[0].id()])
    );
}

pub async fn a_change_of_the_members_read_before_another_stores_nothing<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let sara = member_of(organization).await;
    let sara = admitted(repository, organization, sara).await;
    let members = std::slice::from_ref(&created.admin);
    // Both read the project at members revision 1.
    let (first, first_update) = adding(&created.project, members, &luis, Role::Member);
    let (second, second_update) = adding(&created.project, members, &sara, Role::Member);

    assert_eq!(
        save_members(repository, &first, &first_update).await,
        SaveMembersOutcome::Saved
    );
    assert_eq!(
        save_members(repository, &second, &second_update).await,
        SaveMembersOutcome::Stale
    );

    assert_eq!(
        repository
            .find_membership(created.project.id(), sara.account_id())
            .await
            .unwrap(),
        None
    );
    let stored = repository
        .find_by_id(created.project.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.members_revision(), 2);
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![created.event.id(), first_update.events[0].id()])
    );
}

pub async fn of_two_changes_of_the_members_at_once_only_one_is_saved<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let sara = member_of(organization).await;
    let sara = admitted(repository, organization, sara).await;
    let members = std::slice::from_ref(&created.admin);
    let (first, first_update) = adding(&created.project, members, &luis, Role::Member);
    let (second, second_update) = adding(&created.project, members, &sara, Role::Member);

    let (one, other) = futures::join!(
        save_members(repository, &first, &first_update),
        save_members(repository, &second, &second_update),
    );

    let mut outcomes = vec![one, other];
    outcomes.sort_by_key(|outcome| *outcome == SaveMembersOutcome::Stale);
    assert_eq!(
        outcomes,
        vec![SaveMembersOutcome::Saved, SaveMembersOutcome::Stale]
    );
    let (saved_project, saved, added) = if one == SaveMembersOutcome::Saved {
        (&first, &first_update, &luis)
    } else {
        (&second, &second_update, &sara)
    };
    assert_eq!(members_of(repository, created.project.id()).await.len(), 2);
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![created.event.id(), saved.events[0].id()])
    );

    // Two role changes of the same member, of the same members revision.
    let marta = admitted(repository, organization, created.admin.account_id()).await;
    let members = vec![created.admin.clone(), saved.changes[0].membership().clone()];
    let (to_admin, to_admin_update) =
        changing_role(saved_project, &members, &[marta], added, Role::Admin);
    let (to_reader, to_reader_update) =
        changing_role(saved_project, &members, &[marta], added, Role::ReadOnly);

    let (one, other) = futures::join!(
        save_members_by(
            repository,
            &to_admin,
            &to_admin_update,
            Some(&created.admin)
        ),
        save_members_by(
            repository,
            &to_reader,
            &to_reader_update,
            Some(&created.admin)
        ),
    );

    let mut outcomes = vec![one, other];
    outcomes.sort_by_key(|outcome| *outcome == SaveMembersOutcome::Stale);
    assert_eq!(
        outcomes,
        vec![SaveMembersOutcome::Saved, SaveMembersOutcome::Stale]
    );
    let (role, changed) = if one == SaveMembersOutcome::Saved {
        (Role::Admin, &to_admin_update)
    } else {
        (Role::ReadOnly, &to_reader_update)
    };
    let stored = repository
        .find_membership(created.project.id(), added.account_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.role(), role);
    assert_eq!(stored.revision(), 2);
    let project = repository
        .find_by_id(created.project.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(project.members_revision(), 3);
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![
            created.event.id(),
            saved.events[0].id(),
            changed.events[0].id(),
        ])
    );
}

pub async fn a_change_of_a_membership_of_another_project_is_an_error<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (one, luis) = project_with_member(repository, organization_with_member, &member_of).await;
    let organization = one.project.organization_id();
    let marta = one.admin.account_id();
    let other = creation(organization, marta, "OTRA", "Otra");
    save(repository, &other).await;
    let (_, update) = adding(
        &other.project,
        std::slice::from_ref(&other.admin),
        &luis,
        Role::Member,
    );
    let (changed, _) = adding(
        &one.project,
        std::slice::from_ref(&one.admin),
        &luis,
        Role::Member,
    );

    let result = repository
        .save_members(&changed, &update.changes, &update.events, None)
        .await;

    assert!(result.is_err());
    assert_eq!(
        repository
            .find_membership(other.project.id(), luis.account_id())
            .await
            .unwrap(),
        None
    );
    let stored = repository
        .find_by_id(one.project.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.members_revision(), 1);
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![one.event.id(), other.event.id()])
    );
}

pub async fn someone_whose_membership_would_not_count_is_not_added<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, &organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let members = std::slice::from_ref(&created.admin);
    // The use case read its standing; then, before the save:
    let (expelled_project, expelled_update) =
        adding(&created.project, members, &luis, Role::Member);
    let sara = member_of(organization).await;
    let sara = admitted(repository, organization, sara).await;
    let (readmitted_project, readmitted_update) =
        adding(&created.project, members, &sara, Role::Member);
    // ...one was expelled...
    standing(repository, organization, luis.account_id(), false, 2, FIRST).await;
    // ...and the other expelled and readmitted.
    standing(repository, organization, sara.account_id(), true, 3, 3).await;
    // Someone of another organization, unknown to its copy.
    let (_, pedro) = organization_with_member().await;
    let outsider = OrganizationStanding::new(organization, pedro, true, FIRST, FIRST);
    let (outsider_project, outsider_update) =
        adding(&created.project, members, &outsider, Role::Member);

    assert_eq!(
        save_members(repository, &expelled_project, &expelled_update).await,
        SaveMembersOutcome::NotInOrganization
    );
    assert_eq!(
        save_members(repository, &readmitted_project, &readmitted_update).await,
        SaveMembersOutcome::Stale
    );
    assert_eq!(
        save_members(repository, &outsider_project, &outsider_update).await,
        SaveMembersOutcome::NotInOrganization
    );

    assert_eq!(
        members_of(repository, created.project.id()).await,
        vec![created.admin.clone()]
    );
    let stored = repository
        .find_by_id(created.project.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.members_revision(), 1);
    assert_eq!(sorted(&stored_event_ids).await, vec![created.event.id()]);
}

pub async fn a_membership_is_revoked_only_while_it_does_not_count<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let marta = admitted(repository, organization, created.admin.account_id()).await;
    let (project, update) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &luis,
        Role::Member,
    );
    save_members(repository, &project, &update).await;

    // Expelled, then readmitted: what it had before no longer counts, and is
    // revoked even though it may work again.
    let expelled = standing(repository, organization, luis.account_id(), false, 2, FIRST).await;
    let readmitted = standing(repository, organization, luis.account_id(), true, 3, 3).await;
    let members = members_of(repository, project.id()).await;
    let mut revoked = project.clone();
    let revocation = revoked
        .revoke_member(
            &members,
            &[marta, readmitted],
            &readmitted,
            &marta,
            marta.account_id(),
            new_id,
            later(),
        )
        .unwrap();
    assert_eq!(
        save_members(repository, &revoked, &revocation).await,
        SaveMembersOutcome::Saved
    );
    assert_eq!(
        repository
            .find_membership(project.id(), luis.account_id())
            .await
            .unwrap(),
        None
    );

    // Added again, within the new admission.
    let (regranted, regrant) = adding(
        &revoked,
        std::slice::from_ref(&created.admin),
        &readmitted,
        Role::ReadOnly,
    );
    assert_eq!(
        save_members(repository, &regranted, &regrant).await,
        SaveMembersOutcome::Saved
    );
    // A late reaction, decided with the expulsion in view, would revoke the
    // new membership: it counts, so nothing is saved.
    let members = members_of(repository, project.id()).await;
    let mut late = regranted.clone();
    let late_revocation = late
        .revoke_member(
            &members,
            &[marta, expelled],
            &expelled,
            &marta,
            marta.account_id(),
            new_id,
            later(),
        )
        .unwrap();
    assert_eq!(
        save_members(repository, &late, &late_revocation).await,
        SaveMembersOutcome::StillValid
    );
    assert_eq!(members_of(repository, project.id()).await, members);
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![
            created.event.id(),
            update.events[0].id(),
            revocation.events[0].id(),
            regrant.events[0].id(),
        ])
    );
}

pub async fn a_change_by_an_actor_whose_membership_no_longer_counts_stores_nothing<
    R: ProjectRepository,
>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let marta = created.admin.account_id();
    let (project, update) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &luis,
        Role::Admin,
    );

    // The admin was expelled after the use case authorized it...
    standing(repository, organization, marta, false, 2, FIRST).await;
    assert_eq!(
        save_members_by(repository, &project, &update, Some(&created.admin)).await,
        SaveMembersOutcome::AuthorityLost
    );
    // ...and readmitted: what it was authorized with no longer counts.
    standing(repository, organization, marta, true, 3, 3).await;
    assert_eq!(
        save_members_by(repository, &project, &update, Some(&created.admin)).await,
        SaveMembersOutcome::AuthorityLost
    );
    // An authority of another project is a mistake of the caller.
    let other = creation(organization, marta, "OTRA", "Otra");
    let result = repository
        .save_members(
            &project,
            &update.changes,
            &update.events,
            Some(&other.admin),
        )
        .await;
    assert!(result.is_err());

    assert_eq!(
        members_of(repository, created.project.id()).await,
        vec![created.admin.clone()]
    );
    let stored = repository
        .find_by_id(created.project.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.members_revision(), 1);
    assert_eq!(sorted(&stored_event_ids).await, vec![created.event.id()]);
}

pub async fn taking_away_the_last_admin_that_counts_stores_nothing<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let marta = admitted(repository, organization, created.admin.account_id()).await;
    let (project, update) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &luis,
        Role::Admin,
    );
    save_members(repository, &project, &update).await;
    let members = members_of(repository, project.id()).await;

    // Marta leaves, decided while luis counted as admin...
    let mut leaving = project.clone();
    let removal = leaving
        .remove_member(
            &members,
            &[marta, luis],
            marta.account_id(),
            marta.account_id(),
            new_id(),
            later(),
        )
        .unwrap();
    // ...but luis was expelled before the save.
    standing(repository, organization, luis.account_id(), false, 2, FIRST).await;
    assert_eq!(
        save_members_by(repository, &leaving, &removal, Some(&created.admin)).await,
        SaveMembersOutcome::LastAdmin
    );
    assert_eq!(members_of(repository, project.id()).await, members);

    // With luis counting again (readmitted and added back), she may leave.
    let readmitted = standing(repository, organization, luis.account_id(), true, 3, 3).await;
    let mut regranted = project.clone();
    let regrant = regranted
        .add_member(
            &members,
            &readmitted,
            Role::Admin,
            marta.account_id(),
            new_id,
            later(),
        )
        .unwrap();
    assert_eq!(
        save_members(repository, &regranted, &regrant).await,
        SaveMembersOutcome::Saved
    );
    let members = members_of(repository, project.id()).await;
    let mut leaving = regranted.clone();
    let removal = leaving
        .remove_member(
            &members,
            &[marta, readmitted],
            marta.account_id(),
            marta.account_id(),
            new_id(),
            later(),
        )
        .unwrap();
    assert_eq!(
        save_members_by(repository, &leaving, &removal, Some(&created.admin)).await,
        SaveMembersOutcome::Saved
    );
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![
            created.event.id(),
            update.events[0].id(),
            // Replacing what luis had before writes both changes.
            regrant.events[0].id(),
            regrant.events[1].id(),
            removal.events[0].id(),
        ])
    );
}

pub async fn a_role_change_is_read_back<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let marta = admitted(repository, organization, created.admin.account_id()).await;
    let (project, addition) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &luis,
        Role::Member,
    );
    save_members(repository, &project, &addition).await;
    let members = members_of(repository, project.id()).await;
    let added = addition.changes[0].membership().clone();

    let (changed, update) = changing_role(
        &project,
        &[created.admin.clone(), added.clone()],
        &[marta],
        &luis,
        Role::Admin,
    );
    assert_eq!(members.len(), 2);
    assert_eq!(
        save_members_by(repository, &changed, &update, Some(&created.admin)).await,
        SaveMembersOutcome::Saved
    );

    let promoted = repository
        .find_membership(project.id(), luis.account_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&promoted, update.changes[0].membership());
    assert_eq!(promoted.role(), Role::Admin);
    assert_eq!(promoted.revision(), added.revision() + 1);
    assert_eq!(promoted.admission(), added.admission());
    assert_eq!(promoted.created_at(), added.created_at());
    assert_eq!(promoted.updated_at(), later());
    let stored = repository.find_by_id(project.id()).await.unwrap().unwrap();
    assert_eq!(stored, changed);
    assert_eq!(stored.members_revision(), project.members_revision() + 1);
    assert_eq!(stored.revision(), 1);
    assert_eq!(
        projects_of(repository, organization, luis.account_id()).await,
        vec![(stored, promoted)]
    );
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![
            created.event.id(),
            addition.events[0].id(),
            update.events[0].id(),
        ])
    );
}

pub async fn demoting_the_last_admin_that_counts_stores_nothing<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let marta = admitted(repository, organization, created.admin.account_id()).await;
    let (project, addition) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &luis,
        Role::Admin,
    );
    save_members(repository, &project, &addition).await;
    let members = vec![
        created.admin.clone(),
        addition.changes[0].membership().clone(),
    ];

    // Marta demotes herself, decided while luis counted as admin...
    let (demoted, demotion) =
        changing_role(&project, &members, &[marta, luis], &marta, Role::Member);
    // ...but luis was expelled before the save.
    standing(repository, organization, luis.account_id(), false, 2, FIRST).await;
    assert_eq!(
        save_members_by(repository, &demoted, &demotion, Some(&created.admin)).await,
        SaveMembersOutcome::LastAdmin
    );

    let mut expected = members.clone();
    expected.sort_by_key(Membership::account_id);
    assert_eq!(members_of(repository, project.id()).await, expected);
    let stored = repository.find_by_id(project.id()).await.unwrap().unwrap();
    assert_eq!(stored.members_revision(), project.members_revision());
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![created.event.id(), addition.events[0].id()])
    );
}

pub async fn a_role_change_of_a_membership_that_no_longer_counts_stores_nothing<
    R: ProjectRepository,
>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let marta = admitted(repository, organization, created.admin.account_id()).await;
    let (project, addition) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &luis,
        Role::Member,
    );
    save_members(repository, &project, &addition).await;
    let members = vec![
        created.admin.clone(),
        addition.changes[0].membership().clone(),
    ];
    // Decided while luis counted...
    let (changed, update) = changing_role(&project, &members, &[marta], &luis, Role::Admin);

    // ...but he was expelled before the save...
    standing(repository, organization, luis.account_id(), false, 2, FIRST).await;
    assert_eq!(
        save_members_by(repository, &changed, &update, Some(&created.admin)).await,
        SaveMembersOutcome::Stale
    );
    // ...and readmitted: what he had before still does not count.
    standing(repository, organization, luis.account_id(), true, 3, 3).await;
    assert_eq!(
        save_members_by(repository, &changed, &update, Some(&created.admin)).await,
        SaveMembersOutcome::Stale
    );

    let mut expected = members.clone();
    expected.sort_by_key(Membership::account_id);
    assert_eq!(members_of(repository, project.id()).await, expected);
    let stored = repository.find_by_id(project.id()).await.unwrap().unwrap();
    assert_eq!(stored.members_revision(), project.members_revision());
    assert_eq!(
        sorted(&stored_event_ids).await,
        sorted_ids(vec![created.event.id(), addition.events[0].id()])
    );
}

/// When the only admin is revoked and the Owner's own membership no longer
/// counts (after a transfer of ownership, E18-5, it could be granted within
/// an admission that is over), one save revokes the admin, removes the
/// Owner's old membership and adds a new one as admin (E3-3): the account
/// ends with the new row only.
pub async fn the_owner_whose_membership_no_longer_counts_takes_over_with_a_new_one<
    R: ProjectRepository,
>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, owner) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let organization = created.project.organization_id();
    let marta = created.admin.account_id();
    let (project, addition) = adding(
        &created.project,
        std::slice::from_ref(&created.admin),
        &owner,
        Role::ReadOnly,
    );
    assert_eq!(
        save_members(repository, &project, &addition).await,
        SaveMembersOutcome::Saved
    );

    // The Owner is now within another admission, and marta was expelled.
    let owner_now = standing(repository, organization, owner.account_id(), true, 3, 3).await;
    let marta_now = standing(repository, organization, marta, false, 2, FIRST).await;
    let members = members_of(repository, project.id()).await;
    let mut revoked = project.clone();
    let revocation = revoked
        .revoke_member(
            &members,
            &[marta_now, owner_now],
            &marta_now,
            &owner_now,
            owner.account_id(),
            new_id,
            later(),
        )
        .unwrap();
    assert_eq!(revocation.changes.len(), 3, "{revocation:?}");

    assert_eq!(
        save_members(repository, &revoked, &revocation).await,
        SaveMembersOutcome::Saved
    );
    let stored = members_of(repository, project.id()).await;
    assert_eq!(stored.len(), 1, "{stored:?}");
    assert_eq!(stored[0].account_id(), owner.account_id());
    assert_eq!(stored[0].role(), Role::Admin);
    assert_eq!(stored[0].admission(), owner_now.admission());
    assert!(stored[0].is_valid_under(&owner_now));
    let mut expected = vec![created.event.id(), addition.events[0].id()];
    expected.extend(revocation.events.iter().map(ProjectEvent::id));
    assert_eq!(sorted(&stored_event_ids).await, sorted_ids(expected));
}

// E3-5: the code of a project.

/// The project, one members revision later, with a new code given by its
/// admin, and the event.
fn regenerating(project: &Project, admin: &Membership) -> (Project, ProjectEvent) {
    let mut changed = project.clone();
    let event = changed.regenerate_code(new_code(), admin.account_id(), new_id(), later());
    (changed, event)
}

pub async fn a_project_is_found_by_its_code<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    _stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    assert_eq!(
        save(repository, &created).await,
        CreateProjectOutcome::Saved
    );

    let found = repository
        .find_by_code(created.project.code())
        .await
        .unwrap();
    assert_eq!(found, Some(created.project.clone()));
    assert_eq!(repository.find_by_code(&new_code()).await.unwrap(), None);
}

pub async fn a_code_taken_in_the_server_stores_nothing<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let first = creation(organization, creator, "APP", "Aplicación móvil");
    assert_eq!(save(repository, &first).await, CreateProjectOutcome::Saved);
    let events = sorted(&stored_event_ids).await;

    // Another organization, another key, the same code.
    let (other_organization, other_creator) = organization_with_member().await;
    let (project, admin, event) = Project::create(
        ProjectId::new(new_id()),
        new_id(),
        other_organization,
        ProjectKey::new("WEB").unwrap(),
        ProjectName::new("Web").unwrap(),
        ProjectTemplate::Scrum,
        Language::Spanish,
        first.project.code().clone(),
        other_creator,
        FIRST,
        now(),
    );
    let second = Creation {
        project,
        admin,
        event,
    };
    assert_eq!(
        save(repository, &second).await,
        CreateProjectOutcome::CodeTaken
    );
    assert_eq!(
        repository.find_by_id(second.project.id()).await.unwrap(),
        None
    );
    assert_eq!(sorted(&stored_event_ids).await, events);
}

pub async fn a_new_code_is_read_back_with_its_event<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    save(repository, &created).await;
    let before = sorted(&stored_event_ids).await;

    let (project, event) = regenerating(&created.project, &created.admin);
    assert_eq!(
        repository
            .save_code(&project, std::slice::from_ref(&event), &created.admin)
            .await
            .unwrap(),
        SaveCodeOutcome::Saved
    );

    let stored = repository.find_by_id(project.id()).await.unwrap().unwrap();
    assert_eq!(stored, project);
    assert_eq!(stored.members_revision(), 2);
    assert_eq!(stored.revision(), 1);
    assert_eq!(stored.updated_at(), later());
    assert_eq!(
        repository.find_by_code(project.code()).await.unwrap(),
        Some(project.clone())
    );
    assert_eq!(
        repository
            .find_by_code(created.project.code())
            .await
            .unwrap(),
        None
    );
    // Nobody leaves the project.
    assert_eq!(
        members_of(repository, project.id()).await,
        vec![created.admin.clone()]
    );
    let mut expected = before;
    expected.push(event.id());
    assert_eq!(sorted(&stored_event_ids).await, sorted_ids(expected));
}

pub async fn of_two_new_codes_at_once_only_one_is_saved<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let prepared = prepare_two_new_codes(repository, organization_with_member).await;
    two_new_codes_at_once(repository, &prepared, stored_event_ids).await;
}

/// A stored project, for [`two_new_codes_at_once`]: apart, so a test can
/// hold the storage back for the race alone, not for the preparation.
pub struct TwoNewCodes {
    created: Creation,
}

pub async fn prepare_two_new_codes<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
) -> TwoNewCodes {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    assert_eq!(
        save(repository, &created).await,
        CreateProjectOutcome::Saved
    );
    TwoNewCodes { created }
}

/// Two regenerations of the code of the prepared project, read before
/// either saves: exactly one is saved, with its own event.
pub async fn two_new_codes_at_once<R: ProjectRepository>(
    repository: &R,
    prepared: &TwoNewCodes,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let created = &prepared.created;
    let before = sorted(&stored_event_ids).await;

    let (one, one_event) = regenerating(&created.project, &created.admin);
    let (other, other_event) = regenerating(&created.project, &created.admin);
    // Both start before either is awaited.
    let (first, second) = futures::join!(
        repository.save_code(&one, std::slice::from_ref(&one_event), &created.admin),
        repository.save_code(&other, std::slice::from_ref(&other_event), &created.admin),
    );
    let outcomes = [first.unwrap(), second.unwrap()];
    let (winner, winner_event) = match outcomes {
        [SaveCodeOutcome::Saved, SaveCodeOutcome::Stale] => (&one, &one_event),
        [SaveCodeOutcome::Stale, SaveCodeOutcome::Saved] => (&other, &other_event),
        other => panic!("expected one save and one stale: {other:?}"),
    };
    let stored = repository
        .find_by_id(created.project.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&stored, winner);
    let mut expected = before;
    expected.push(winner_event.id());
    assert_eq!(sorted(&stored_event_ids).await, sorted_ids(expected));
}

pub async fn a_new_code_another_project_has_stores_nothing<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    save(repository, &created).await;
    let (other_organization, other_creator) = organization_with_member().await;
    let other = creation(other_organization, other_creator, "WEB", "Web");
    save(repository, &other).await;
    let before = sorted(&stored_event_ids).await;

    let mut project = created.project.clone();
    let event = project.regenerate_code(other.project.code().clone(), creator, new_id(), later());
    assert_eq!(
        repository
            .save_code(&project, std::slice::from_ref(&event), &created.admin)
            .await
            .unwrap(),
        SaveCodeOutcome::CodeTaken
    );
    assert_eq!(
        repository.find_by_id(created.project.id()).await.unwrap(),
        Some(created.project.clone())
    );
    assert_eq!(sorted(&stored_event_ids).await, before);
}

pub async fn a_new_code_by_an_actor_whose_membership_no_longer_counts_stores_nothing<
    R: ProjectRepository,
>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    save(repository, &created).await;
    let before = sorted(&stored_event_ids).await;
    // Expelled after the use case checked it.
    standing(repository, organization, creator, false, 2, FIRST).await;

    let (project, event) = regenerating(&created.project, &created.admin);
    assert_eq!(
        repository
            .save_code(&project, std::slice::from_ref(&event), &created.admin)
            .await
            .unwrap(),
        SaveCodeOutcome::AuthorityLost
    );
    assert_eq!(sorted(&stored_event_ids).await, before);
    // Also with a code another project has: no new try for whoever lost
    // access.
    let (other_organization, other_creator) = organization_with_member().await;
    let other = creation(other_organization, other_creator, "WEB", "Web");
    assert_eq!(save(repository, &other).await, CreateProjectOutcome::Saved);
    let before = sorted(&stored_event_ids).await;
    let mut taken = created.project.clone();
    let event = taken.regenerate_code(other.project.code().clone(), creator, new_id(), later());
    assert_eq!(
        repository
            .save_code(&taken, std::slice::from_ref(&event), &created.admin)
            .await
            .unwrap(),
        SaveCodeOutcome::AuthorityLost
    );
    assert_eq!(
        repository.find_by_id(created.project.id()).await.unwrap(),
        Some(created.project.clone())
    );
    assert_eq!(sorted(&stored_event_ids).await, before);
}

pub async fn a_removal_by_an_admin_is_remembered_until_added_again<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    member_of: impl AsyncFn(OrganizationId) -> AccountId,
    _stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (created, luis) =
        project_with_member(repository, organization_with_member, &member_of).await;
    let project_id = created.project.id();
    let marta = created.admin.clone();
    let removed = async || {
        repository
            .was_removed_by_admin(project_id, luis.account_id())
            .await
            .unwrap()
    };
    assert!(!removed().await);

    // Added, then removed by the admin.
    let (project, update) = adding(
        &created.project,
        std::slice::from_ref(&marta),
        &luis,
        Role::Member,
    );
    assert_eq!(
        save_members_by(repository, &project, &update, Some(&marta)).await,
        SaveMembersOutcome::Saved
    );
    let added = update.changes[0].membership().clone();
    let members = vec![marta.clone(), added.clone()];
    let mut removing = project.clone();
    let update = removing
        .remove_member(
            &members,
            &[],
            luis.account_id(),
            marta.account_id(),
            new_id(),
            later(),
        )
        .unwrap();
    assert_eq!(
        save_members_by(repository, &removing, &update, Some(&marta)).await,
        SaveMembersOutcome::Saved
    );
    assert!(removed().await);
    // Only for that project.
    assert!(
        !repository
            .was_removed_by_admin(ProjectId::new(new_id()), luis.account_id())
            .await
            .unwrap()
    );

    // Added again: forgotten.
    let (project, update) = adding(&removing, std::slice::from_ref(&marta), &luis, Role::Member);
    assert_eq!(
        save_members_by(repository, &project, &update, Some(&marta)).await,
        SaveMembersOutcome::Saved
    );
    assert!(!removed().await);

    // Leaving on its own is no removal by an admin.
    let again = update.changes[0].membership().clone();
    let members = vec![marta.clone(), again.clone()];
    let mut leaving = project.clone();
    let update = leaving
        .remove_member(
            &members,
            &[],
            luis.account_id(),
            luis.account_id(),
            new_id(),
            later(),
        )
        .unwrap();
    assert_eq!(
        save_members_by(repository, &leaving, &update, Some(&again)).await,
        SaveMembersOutcome::Saved
    );
    assert!(!removed().await);
}

pub async fn a_taken_key_is_reported_before_a_taken_code<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let first = creation(organization, creator, "APP", "Aplicación móvil");
    assert_eq!(save(repository, &first).await, CreateProjectOutcome::Saved);
    let events = sorted(&stored_event_ids).await;

    // A new identifier, the same key and the same code.
    let (project, admin, event) = Project::create(
        ProjectId::new(new_id()),
        new_id(),
        organization,
        ProjectKey::new("APP").unwrap(),
        ProjectName::new("Otra").unwrap(),
        ProjectTemplate::Scrum,
        Language::Spanish,
        first.project.code().clone(),
        creator,
        FIRST,
        now(),
    );
    let second = Creation {
        project,
        admin,
        event,
    };
    assert_eq!(
        save(repository, &second).await,
        CreateProjectOutcome::KeyTaken
    );
    assert_eq!(
        repository.find_by_id(second.project.id()).await.unwrap(),
        None
    );
    assert_eq!(sorted(&stored_event_ids).await, events);
}

/// `project` changed by its admin (E2-4).
fn editing(
    project: &Project,
    admin: &Membership,
    key: &str,
    name: &str,
    description: &str,
) -> (Project, ProjectEvent) {
    let mut edited = project.clone();
    let details = ProjectDetails {
        key: ProjectKey::new(key).unwrap(),
        name: ProjectName::new(name).unwrap(),
        description: ProjectDescription::new(description).unwrap(),
    };
    let event = edited
        .edit(details, admin.account_id(), new_id, later())
        .unwrap();
    (edited, event)
}

async fn found_by<R: ProjectRepository>(
    repository: &R,
    organization: OrganizationId,
    key: &str,
) -> Option<Project> {
    let key = ProjectKey::new(key).unwrap();
    repository.find_by_key(organization, &key).await.unwrap()
}

/// The new details are read back, with every way of finding the project,
/// and the key it had still finds it and is still its own.
pub async fn new_details_are_read_back_and_the_old_key_stays<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    save(repository, &created).await;
    let admin = &created.admin;
    let mut events = sorted(&stored_event_ids).await;

    let (shop, event) = editing(&created.project, admin, "SHOP", "Tienda", "Venta\nen línea");
    let saved = repository
        .save_details(&shop, std::slice::from_ref(&event), admin)
        .await
        .unwrap();
    assert_eq!(saved, SaveDetailsOutcome::Saved);
    events.push(event.id());
    assert_eq!(sorted(&stored_event_ids).await, sorted_ids(events));

    let stored = repository.find_by_id(shop.id()).await.unwrap();
    assert_eq!(stored, Some(shop.clone()));
    assert_eq!(shop.revision(), 2);
    assert_eq!(shop.members_revision(), 1);
    for key in ["SHOP", "APP"] {
        let found = found_by(repository, organization, key).await;
        assert_eq!(found, Some(shop.clone()), "{key}");
    }
    let mine = repository
        .find_projects_of_member(organization, creator)
        .await
        .unwrap();
    assert_eq!(mine, vec![(shop.clone(), admin.clone())]);

    // Neither key is free, for a new project or for another one.
    for key in ["SHOP", "APP"] {
        let other = creation(organization, creator, key, "Otra");
        assert_eq!(
            save(repository, &other).await,
            CreateProjectOutcome::KeyTaken
        );
    }
    let web = creation(organization, creator, "WEB", "Web");
    assert_eq!(save(repository, &web).await, CreateProjectOutcome::Saved);
    let before = sorted(&stored_event_ids).await;
    for key in ["SHOP", "APP"] {
        let (taken, event) = editing(&web.project, &web.admin, key, "Web nueva", "");
        let refused = repository
            .save_details(&taken, std::slice::from_ref(&event), &web.admin)
            .await
            .unwrap();
        assert_eq!(refused, SaveDetailsOutcome::KeyTaken);
        let stored = repository.find_by_id(web.project.id()).await.unwrap();
        assert_eq!(stored, Some(web.project.clone()));
    }
    assert_eq!(sorted(&stored_event_ids).await, before);

    // The project takes its old key back, without a description.
    let (back, event) = editing(&shop, admin, "APP", "Tienda", "");
    let saved = repository
        .save_details(&back, std::slice::from_ref(&event), admin)
        .await
        .unwrap();
    assert_eq!(saved, SaveDetailsOutcome::Saved);
    let found = found_by(repository, organization, "SHOP").await;
    assert_eq!(found, Some(back.clone()));

    // Its rules are saved the same way (E2-6), and stay when it is edited.
    assert_eq!(back.rules(), ProjectRules::default());
    for (index, rules) in [
        (true, true, true),
        (false, false, true),
        (false, true, false),
    ]
    .into_iter()
    .enumerate()
    {
        let current = repository.find_by_id(back.id()).await.unwrap().unwrap();
        let rules = ProjectRules {
            parallel_sprints: rules.0,
            delete_with_subtasks: rules.1,
            release_with_open_issues: rules.2,
        };
        let mut ruled = current.clone();
        let event = ruled
            .change_rules(rules, admin.account_id(), new_id, later())
            .unwrap();
        let saved = repository
            .save_details(&ruled, std::slice::from_ref(&event), admin)
            .await
            .unwrap();
        assert_eq!(saved, SaveDetailsOutcome::Saved);
        let (edited, event) = editing(&ruled, admin, "APP", &format!("Tienda {index}"), "");
        let saved = repository
            .save_details(&edited, std::slice::from_ref(&event), admin)
            .await
            .unwrap();
        assert_eq!(saved, SaveDetailsOutcome::Saved);
        let stored = repository.find_by_id(back.id()).await.unwrap();
        assert_eq!(stored.as_ref().map(Project::rules), Some(rules));
        assert_eq!(stored, Some(edited));
    }
}

/// Of two changes of one revision only one is saved, and one read before a
/// change of the members, or by someone who lost access, is not.
pub async fn stale_details_are_not_saved<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    save(repository, &created).await;
    let admin = &created.admin;
    let before = sorted(&stored_event_ids).await;

    let (one, one_event) = editing(&created.project, admin, "ONE", "Uno", "");
    let (two, two_event) = editing(&created.project, admin, "TWO", "Dos", "");
    // Both start before either is awaited.
    let (first, second) = futures::join!(
        repository.save_details(&one, std::slice::from_ref(&one_event), admin),
        repository.save_details(&two, std::slice::from_ref(&two_event), admin),
    );
    let (winner, loser, winner_event) = match [first.unwrap(), second.unwrap()] {
        [SaveDetailsOutcome::Saved, SaveDetailsOutcome::Stale] => (&one, "TWO", &one_event),
        [SaveDetailsOutcome::Stale, SaveDetailsOutcome::Saved] => (&two, "ONE", &two_event),
        other => panic!("expected one save and one stale: {other:?}"),
    };
    let stored = repository.find_by_id(winner.id()).await.unwrap();
    assert_eq!(stored.as_ref(), Some(winner));
    // The loser took no key.
    assert_eq!(found_by(repository, organization, loser).await, None);
    let mut expected = before;
    expected.push(winner_event.id());
    let expected = sorted_ids(expected);
    assert_eq!(sorted(&stored_event_ids).await, expected);

    // The members changed after it was read.
    let (renamed, event) = editing(winner, admin, "NEW", "Nuevo", "");
    let (recoded, code_event) = regenerating(winner, admin);
    let saved = repository
        .save_code(&recoded, std::slice::from_ref(&code_event), admin)
        .await
        .unwrap();
    assert_eq!(saved, SaveCodeOutcome::Saved);
    let refused = repository
        .save_details(&renamed, std::slice::from_ref(&event), admin)
        .await
        .unwrap();
    assert_eq!(refused, SaveDetailsOutcome::Stale);

    // Expelled after the use case checked it.
    standing(repository, organization, creator, false, 2, FIRST).await;
    let (renamed, event) = editing(&recoded, admin, "NEW", "Nuevo", "");
    let refused = repository
        .save_details(&renamed, std::slice::from_ref(&event), admin)
        .await
        .unwrap();
    assert_eq!(refused, SaveDetailsOutcome::AuthorityLost);
    let stored = repository.find_by_id(winner.id()).await.unwrap();
    assert_eq!(stored, Some(recoded));
}

/// Of two changes at once that want one free key, one gets it.
pub async fn of_two_projects_that_want_one_key_at_once_only_one_gets_it<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    _stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let app = creation(organization, creator, "APP", "Aplicación móvil");
    let web = creation(organization, creator, "WEB", "Web");
    save(repository, &app).await;
    save(repository, &web).await;
    let new = creation(organization, creator, "SHOP", "Nueva");

    let (one, one_event) = editing(&app.project, &app.admin, "SHOP", "Uno", "");
    let (two, two_event) = editing(&web.project, &web.admin, "SHOP", "Dos", "");
    let (first, second, third) = futures::join!(
        repository.save_details(&one, std::slice::from_ref(&one_event), &app.admin),
        repository.save_details(&two, std::slice::from_ref(&two_event), &web.admin),
        repository.save_new(&new.project, &new.admin, std::slice::from_ref(&new.event)),
    );
    let got = [
        first.unwrap() == SaveDetailsOutcome::Saved,
        second.unwrap() == SaveDetailsOutcome::Saved,
        third.unwrap() == CreateProjectOutcome::Saved,
    ];
    assert_eq!(got.iter().filter(|got| **got).count(), 1, "{got:?}");
    let owner = found_by(repository, organization, "SHOP").await.unwrap();
    assert_eq!(owner.key().as_str(), "SHOP");
}

/// A deleted project is not found in any way, its keys and its code are
/// free, and the other projects stay.
pub async fn a_deleted_project_is_gone_and_its_keys_are_free<R: ProjectRepository>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    save(repository, &created).await;
    let web = creation(organization, creator, "WEB", "Web");
    save(repository, &web).await;
    let admin = &created.admin;
    let (shop, event) = editing(&created.project, admin, "SHOP", "Tienda", "Venta");
    repository
        .save_details(&shop, std::slice::from_ref(&event), admin)
        .await
        .unwrap();
    let mut events = sorted(&stored_event_ids).await;

    // Read before the last change: nothing is deleted.
    let stale = created.project.clone().delete(creator, new_id(), later());
    let refused = repository
        .delete(&created.project, &stale, admin)
        .await
        .unwrap();
    assert_eq!(refused, DeleteProjectOutcome::Stale);
    assert_eq!(sorted(&stored_event_ids).await, events);

    let one = shop.clone().delete(creator, new_id(), later());
    let two = shop.clone().delete(creator, new_id(), later());
    let (first, second) = futures::join!(
        repository.delete(&shop, &one, admin),
        repository.delete(&shop, &two, admin),
    );
    let winner = match [first.unwrap(), second.unwrap()] {
        [DeleteProjectOutcome::Deleted, DeleteProjectOutcome::Stale] => &one,
        [DeleteProjectOutcome::Stale, DeleteProjectOutcome::Deleted] => &two,
        other => panic!("expected one deletion and one stale: {other:?}"),
    };
    events.push(winner.id());
    assert_eq!(sorted(&stored_event_ids).await, sorted_ids(events));

    assert_eq!(repository.find_by_id(shop.id()).await.unwrap(), None);
    assert_eq!(repository.find_by_code(shop.code()).await.unwrap(), None);
    assert_eq!(members_of(repository, shop.id()).await, vec![]);
    let mine = repository
        .find_projects_of_member(organization, creator)
        .await
        .unwrap();
    assert_eq!(mine, vec![(web.project.clone(), web.admin.clone())]);
    for key in ["SHOP", "APP"] {
        assert_eq!(found_by(repository, organization, key).await, None);
        let new = creation(organization, creator, key, "Nueva");
        assert_eq!(save(repository, &new).await, CreateProjectOutcome::Saved);
    }
}

/// Whoever lost access after the use case checked it deletes nothing.
pub async fn a_deletion_by_an_actor_whose_membership_no_longer_counts_changes_nothing<
    R: ProjectRepository,
>(
    repository: &R,
    organization_with_member: impl AsyncFn() -> (OrganizationId, AccountId),
    _member_of: impl AsyncFn(OrganizationId) -> AccountId,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (organization, creator) = organization_with_member().await;
    let created = creation(organization, creator, "APP", "Aplicación móvil");
    save(repository, &created).await;
    let before = sorted(&stored_event_ids).await;
    standing(repository, organization, creator, false, 2, FIRST).await;
    let event = created.project.clone().delete(creator, new_id(), later());
    let refused = repository
        .delete(&created.project, &event, &created.admin)
        .await
        .unwrap();
    assert_eq!(refused, DeleteProjectOutcome::AuthorityLost);
    let stored = repository.find_by_id(created.project.id()).await.unwrap();
    assert_eq!(stored, Some(created.project.clone()));
    assert_eq!(
        members_of(repository, created.project.id()).await,
        vec![created.admin]
    );
    assert_eq!(sorted(&stored_event_ids).await, before);
}
