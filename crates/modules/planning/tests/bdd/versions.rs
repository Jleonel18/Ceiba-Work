//! Steps of the versions of a project (E7-1, D84).

use std::collections::HashMap;
use std::sync::Mutex;

use ceiba_planning::application::ports::{
    StorageError, VersionEventPublisher, VersionRepository as _,
};
use ceiba_planning::application::{
    ListVersions, ReleaseVersion, SaveVersion, VersionDraft, VersionError, VersionRelease,
};
use ceiba_planning::domain::{Version, VersionEvent, VersionId, VersionViolation};
use ceiba_planning::testing::InMemoryVersionRepository;
use cucumber::{given, then, when};

use crate::support::PlanningWorld;

/// Remembers every event of a version published after it was stored.
#[derive(Debug, Default)]
pub struct VersionPublisher(Mutex<Vec<VersionEvent>>);

impl VersionEventPublisher for VersionPublisher {
    async fn publish(&self, event: VersionEvent) -> Result<(), StorageError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct VersionsState {
    repository: InMemoryVersionRepository,
    /// The versions of the scenario by the name they were created with.
    named: HashMap<String, VersionId>,
    last: Option<Result<Version, VersionError>>,
    listed: Option<Result<Vec<Version>, VersionError>>,
    published: VersionPublisher,
}

impl VersionsState {
    pub(crate) fn named(&self, name: &str) -> VersionId {
        *self
            .named
            .get(name)
            .unwrap_or_else(|| panic!("no version named {name:?}"))
    }

    async fn stored(&self, name: &str) -> Version {
        self.repository
            .find(self.named(name))
            .await
            .unwrap()
            .expect("the version is stored")
    }

    fn events(&self, name: &str) -> Vec<VersionEvent> {
        self.repository
            .stored_events()
            .into_iter()
            .filter(|event| event.name() == name)
            .collect()
    }

    fn succeeded(&self) {
        assert!(matches!(self.last, Some(Ok(_))), "{:?}", self.last);
    }
}

fn draft(name: &str) -> VersionDraft {
    VersionDraft {
        name: name.to_owned(),
        description: None,
        release_date: None,
    }
}

async fn create(world: &mut PlanningWorld, username: &str, key: &str, draft: VersionDraft) {
    let actor = world.account(username);
    let result = SaveVersion::new(
        &world.versions.repository,
        &world.access,
        &world.clock,
        &world.ids,
    )
    .create(actor, world.organization, world.project(key), draft)
    .await;
    if let Ok(version) = &result {
        world
            .versions
            .named
            .insert(version.name().as_str().to_owned(), version.id());
    }
    world.versions.last = Some(result);
}

async fn edit(
    world: &mut PlanningWorld,
    username: &str,
    name: &str,
    key: &str,
    revision: u64,
    new_name: &str,
) {
    let actor = world.account(username);
    let result = SaveVersion::new(
        &world.versions.repository,
        &world.access,
        &world.clock,
        &world.ids,
    )
    .edit(
        actor,
        world.organization,
        world.project(key),
        world.versions.named(name),
        revision,
        draft(new_name),
    )
    .await;
    world.versions.last = Some(result);
}

async fn release(
    world: &mut PlanningWorld,
    username: &str,
    name: &str,
    key: &str,
    release: VersionRelease,
) {
    let actor = world.account(username);
    let result = ReleaseVersion::new(
        &world.versions.repository,
        &world.access,
        &world.rules,
        &world.rules,
        &world.versions.published,
        &world.clock,
        &world.ids,
    )
    .execute(
        actor,
        world.organization,
        world.project(key),
        world.versions.named(name),
        release,
    )
    .await;
    world.versions.last = Some(result);
}

#[given(expr = "que el proyecto {string} tiene la versión {string}")]
async fn has_version(world: &mut PlanningWorld, key: String, name: String) {
    create(world, "marta", &key, draft(&name)).await;
    world.versions.succeeded();
    world.clock.advance();
}

#[given(expr = "que el proyecto {string} tiene las versiones {string} y {string}")]
async fn has_versions(world: &mut PlanningWorld, key: String, first: String, second: String) {
    for name in [first, second] {
        has_version(world, key.clone(), name).await;
    }
}

#[given(
    expr = "que {string} publicó la versión {string} del proyecto {string} dejando lo abierto sin versión"
)]
async fn released_before(world: &mut PlanningWorld, username: String, name: String, key: String) {
    let revision = world.versions.stored(&name).await.revision();
    let asked = VersionRelease {
        revision,
        move_to: None,
    };
    release(world, &username, &name, &key, asked).await;
    world.versions.succeeded();
}

#[given(expr = "que {string} editó la versión {string} del proyecto {string} y la llamó {string}")]
async fn edited_before(
    world: &mut PlanningWorld,
    username: String,
    name: String,
    key: String,
    new_name: String,
) {
    let revision = world.versions.stored(&name).await.revision();
    edit(world, &username, &name, &key, revision, &new_name).await;
    world.versions.succeeded();
}

#[when(expr = "{string} crea en el proyecto {string} la versión {string}")]
async fn creates(world: &mut PlanningWorld, username: String, key: String, name: String) {
    create(world, &username, &key, draft(&name)).await;
}

#[when(
    expr = "{string} crea en el proyecto {string} la versión {string} con la descripción {string} y la fecha {string}"
)]
async fn creates_whole(
    world: &mut PlanningWorld,
    username: String,
    key: String,
    name: String,
    description: String,
    date: String,
) {
    let draft = VersionDraft {
        name,
        description: Some(description),
        release_date: Some(date),
    };
    create(world, &username, &key, draft).await;
}

#[when(regex = r#"^"([^"]+)" crea en el proyecto "([^"]+)" una versión con (.+)$"#)]
async fn creates_invalid(world: &mut PlanningWorld, username: String, key: String, data: String) {
    let mut asked = draft("2.0");
    match data.as_str() {
        "un nombre vacío" => asked.name = "  ".to_owned(),
        "un nombre de 65 caracteres" => asked.name = "ñ".repeat(65),
        "una descripción de 1001 caracteres" => asked.description = Some("ñ".repeat(1001)),
        date => {
            let date = date.trim_start_matches("la fecha ").trim_matches('"');
            asked.release_date = Some(date.to_owned());
        }
    }
    create(world, &username, &key, asked).await;
}

#[when(expr = "{string} lista las versiones del proyecto {string}")]
async fn lists(world: &mut PlanningWorld, username: String, key: String) {
    let actor = world.account(&username);
    let result = ListVersions::new(&world.versions.repository, &world.access)
        .execute(actor, world.organization, world.project(&key))
        .await;
    world.versions.listed = Some(result);
}

#[when(
    expr = "{string} edita la versión {string} del proyecto {string} desde la revisión {int} y la llama {string}"
)]
async fn edits(
    world: &mut PlanningWorld,
    username: String,
    name: String,
    key: String,
    revision: u64,
    new_name: String,
) {
    edit(world, &username, &name, &key, revision, &new_name).await;
}

#[when(
    regex = r#"^"([^"]+)" publica la versión "([^"]+)" del proyecto "([^"]+)" desde la revisión (\d+) y (?:deja lo abierto sin versión|lleva lo abierto a "([^"]+)")$"#
)]
async fn releases(
    world: &mut PlanningWorld,
    username: String,
    name: String,
    key: String,
    revision: u64,
    move_to: String,
) {
    let move_to = (!move_to.is_empty()).then(|| world.versions.named(&move_to));
    release(
        world,
        &username,
        &name,
        &key,
        VersionRelease { revision, move_to },
    )
    .await;
}

#[then("la versión se guarda")]
async fn is_saved(world: &mut PlanningWorld) {
    world.versions.succeeded();
}

#[then(expr = "la versión {string} está sin publicar en la revisión {int}")]
async fn is_unreleased(world: &mut PlanningWorld, name: String, revision: u64) {
    let version = world.versions.stored(&name).await;
    assert!(!version.is_released());
    assert_eq!(version.revision(), revision);
}

#[then(
    expr = "la versión {string} está publicada en la revisión {int} con el momento en que se publicó"
)]
async fn is_released(world: &mut PlanningWorld, name: String, revision: u64) {
    world.versions.succeeded();
    let version = world.versions.stored(&name).await;
    assert_eq!(
        version.released_at(),
        Some(ceiba_kernel::Clock::now(&world.clock))
    );
    assert_eq!(version.revision(), revision);
}

#[then(expr = "la versión {string} tiene la descripción {string} y la fecha {string}")]
async fn has_fields(world: &mut PlanningWorld, name: String, description: String, date: String) {
    let version = world.versions.stored(&name).await;
    assert_eq!(
        version.description().map(|text| text.as_str()),
        Some(description.as_str())
    );
    assert_eq!(
        version.release_date().map(|date| date.to_string()),
        Some(date)
    );
}

#[then(expr = "la versión {string} no tiene descripción ni fecha")]
async fn has_only_name(world: &mut PlanningWorld, name: String) {
    let version = world.versions.stored(&name).await;
    assert_eq!(version.description(), None);
    assert_eq!(version.release_date(), None);
}

#[then(expr = "la versión {string} se llama ahora {string} y está en la revisión {int}")]
async fn is_renamed(world: &mut PlanningWorld, name: String, new_name: String, revision: u64) {
    let version = world.versions.stored(&name).await;
    assert_eq!(version.name().as_str(), new_name);
    assert_eq!(version.revision(), revision);
}

#[then(expr = "recibe las versiones {string} y {string} en ese orden")]
async fn receives(world: &mut PlanningWorld, first: String, second: String) {
    let listed = world.versions.listed.as_ref().unwrap().as_ref().unwrap();
    let names: Vec<_> = listed
        .iter()
        .map(|version| version.name().as_str())
        .collect();
    assert_eq!(names, [first, second]);
}

#[then(expr = "se emite {string} sin la descripción")]
async fn emits(world: &mut PlanningWorld, name: String) {
    let events = world.versions.events(&name);
    let event = events.last().expect("the event is stored");
    let shown = format!("{event:?}");
    assert!(!shown.to_lowercase().contains("descripti"), "{shown}");
    assert!(!shown.contains("Acceso con clave"), "{shown}");
}

#[then(expr = "no se emite {string}")]
async fn does_not_emit(world: &mut PlanningWorld, name: String) {
    world.versions.succeeded();
    assert!(world.versions.events(&name).is_empty());
}

#[then(
    regex = r#"^se emite "VersionReleased" que (?:deja lo abierto sin versión|lleva lo abierto a "([^"]+)")$"#
)]
async fn emits_released(world: &mut PlanningWorld, destination: String) {
    let expected = (!destination.is_empty()).then(|| world.versions.named(&destination));
    match world.versions.events("VersionReleased").as_slice() {
        [
            VersionEvent::VersionReleased {
                move_to, revision, ..
            },
        ] => {
            assert_eq!(*move_to, expected);
            assert_eq!(*revision, 2);
        }
        other => panic!("expected one VersionReleased, got {other:?}"),
    }
}

#[then("se avisa a los demás de \"VersionReleased\"")]
async fn publishes(world: &mut PlanningWorld) {
    let published = world.versions.published.0.lock().unwrap();
    let names: Vec<_> = published.iter().map(VersionEvent::name).collect();
    assert_eq!(names, ["VersionReleased"]);
}

#[then(regex = r"^la versión se rechaza porque (.+)$")]
async fn is_refused(world: &mut PlanningWorld, reason: String) {
    use VersionError as E;
    use VersionViolation as V;
    let expected = match reason.as_str() {
        "ya hay otra con ese nombre" => E::NameTaken,
        "no tiene permiso" => E::NotAllowed,
        "el proyecto no se encuentra" => E::NotFound,
        "la versión no se encuentra" => E::VersionNotFound,
        "cambió mientras tanto" => E::ChangedMeanwhile,
        "ya está publicada" => E::Violation(V::Released),
        "el destino no es una versión sin publicar" => E::DestinationNotUnreleased,
        "tiene tareas abiertas" => E::OpenIssues,
        "el nombre está vacío" => E::Violation(V::NameMissing),
        "el nombre es demasiado largo" => E::Violation(V::NameTooLong),
        "la descripción es demasiado larga" => E::Violation(V::DescriptionTooLong),
        "la fecha no es válida" => E::Violation(V::DateMalformed),
        other => panic!("unknown reason {other:?}"),
    };
    assert_eq!(world.versions.last, Some(Err(expected)));
}
