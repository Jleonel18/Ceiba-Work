//! Scenarios of the plugins module (E11-1 to E11-9).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use ceiba_kernel::{IdGenerator, SystemClock, UuidV7Generator};
use ceiba_plugins::application::ports::{
    DownloadError, PluginAccess, PluginChoiceRepository as _, ProjectPermission,
    ProjectPluginAccess, StorageError,
};
use ceiba_plugins::application::{
    ChoosePlugins, ChoosePluginsCommand, ChoosePluginsError, DownloadPlugin, DownloadPluginError,
    ErasePluginData, ErasePluginDataError, IsPluginChosen, IsPluginOn, KeepPrograms, PluginsView,
    TurnProjectPlugin, TurnProjectPluginError, ViewPlugins, ViewPluginsError, ViewProjectPlugins,
};
use ceiba_plugins::domain::{
    AccountId, InstalledPlugins, MissingPlugin, OrganizationId, Plugin, PluginChoice,
    PluginsChosen, ProjectId, ProjectPlugin, Selection, SelectionViolation, WorkspaceUse,
};
use ceiba_plugins::testing::{InMemoryPluginChoiceRepository, InMemoryPrograms};
use cucumber::{World, given, then, when};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Refusal {
    Violation(SelectionViolation),
    NotAllowed,
    NotInstalled(Plugin),
    InUse,
    ChangedMeanwhile,
    ProjectNotFound,
    NotPerProject(Plugin),
    NotChosen,
    NotTrusted,
    NotDownloaded,
}

/// Only the owner manages the plugins.
#[derive(Debug, Default)]
struct OnlyOwner(Option<(AccountId, OrganizationId)>);

impl PluginAccess for OnlyOwner {
    async fn may_manage_plugins(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<bool, StorageError> {
        Ok(self.0 == Some((actor, organization)))
    }
}

/// What each account is in each project: an admin, or only a member.
#[derive(Debug, Default)]
struct Members(HashMap<(ProjectId, AccountId), ProjectPermission>);

impl ProjectPluginAccess for Members {
    async fn may_turn_plugins(
        &self,
        actor: AccountId,
        _organization: OrganizationId,
        project: ProjectId,
    ) -> Result<ProjectPermission, StorageError> {
        let known = self.0.get(&(project, actor)).copied();
        Ok(known.unwrap_or(ProjectPermission::NotFound))
    }
}

#[derive(Debug, Default, World)]
struct PluginsWorld {
    choices: InMemoryPluginChoiceRepository,
    programs: InMemoryPrograms,
    access: OnlyOwner,
    accounts: HashMap<String, AccountId>,
    seen: u32,
    shown: Option<PluginChoice>,
    kept: Vec<Plugin>,
    projects: HashMap<String, ProjectId>,
    members: Members,
    in_project: Vec<ProjectPlugin>,
    refused: Option<Refusal>,
}

fn plugin(id: &str) -> Plugin {
    Plugin::from_id(id).unwrap()
}

fn plugins(list: &str) -> Vec<Plugin> {
    list.split(", ").map(plugin).collect()
}

impl PluginsWorld {
    fn account(&mut self, name: &str) -> AccountId {
        *self
            .accounts
            .entry(name.to_owned())
            .or_insert_with(|| AccountId::new(UuidV7Generator::new(SystemClock).generate()))
    }

    fn organization(&self) -> OrganizationId {
        self.access.0.unwrap().1
    }

    async fn choose(&mut self, name: &str, workspace_use: &str, plugins: Vec<Plugin>) {
        let actor = self.account(name);
        let workspace_use = WorkspaceUse::from_id(workspace_use).unwrap();
        let selection = match Selection::new(workspace_use, plugins) {
            Ok(selection) => selection,
            Err(violation) => {
                self.refused = Some(Refusal::Violation(violation));
                return;
            }
        };
        let ids = UuidV7Generator::new(SystemClock);
        let answer = ChoosePlugins::new(
            &self.choices,
            &self.access,
            &self.programs,
            &SystemClock,
            &ids,
        )
        .execute(ChoosePluginsCommand {
            actor,
            organization: self.organization(),
            selection,
            seen_revision: self.seen,
        })
        .await;
        self.refused = match answer {
            Ok(chosen) => {
                self.seen = chosen.choice.revision();
                assert_eq!(chosen.missing, self.missing().await);
                None
            }
            Err(ChoosePluginsError::NotAllowed) => Some(Refusal::NotAllowed),
            Err(ChoosePluginsError::NotInstalled(plugin)) => Some(Refusal::NotInstalled(plugin)),
            Err(ChoosePluginsError::ChangedMeanwhile) => Some(Refusal::ChangedMeanwhile),
            Err(ChoosePluginsError::Storage(error)) => panic!("{error:?}"),
        };
    }

    async fn view(&mut self, name: &str) {
        let actor = self.account(name);
        let answer = ViewPlugins::new(&self.choices, &self.access, &self.programs)
            .execute(actor, self.organization())
            .await;
        match answer {
            Ok(view) => {
                self.shown = view.choice;
                self.kept = view.kept;
            }
            Err(ViewPluginsError::NotAllowed) => self.refused = Some(Refusal::NotAllowed),
            Err(ViewPluginsError::Storage(error)) => panic!("{error:?}"),
        }
    }

    /// What its owner sees.
    async fn seen_by_owner(&self) -> PluginsView {
        let owner = self.access.0.unwrap().0;
        ViewPlugins::new(&self.choices, &self.access, &self.programs)
            .execute(owner, self.organization())
            .await
            .unwrap()
    }

    async fn stored(&mut self) -> Option<PluginChoice> {
        self.seen_by_owner().await.choice
    }

    async fn missing(&self) -> Vec<Plugin> {
        self.seen_by_owner().await.missing
    }

    async fn download(&mut self, name: &str, plugin: Plugin) {
        let actor = self.account(name);
        let answer = DownloadPlugin::new(&self.choices, &self.access, &self.programs)
            .execute(actor, self.organization(), plugin)
            .await;
        self.refused = match answer {
            Ok(()) => None,
            Err(DownloadPluginError::NotAllowed) => Some(Refusal::NotAllowed),
            Err(DownloadPluginError::NotChosen) => Some(Refusal::NotChosen),
            Err(DownloadPluginError::Download(DownloadError::NotTrusted)) => {
                Some(Refusal::NotTrusted)
            }
            Err(DownloadPluginError::Download(DownloadError::Unreachable(_))) => {
                Some(Refusal::NotDownloaded)
            }
            Err(error) => panic!("{error:?}"),
        };
    }

    async fn assert_choice(&mut self, workspace_use: &str, plugins: Vec<Plugin>) {
        let expected =
            Selection::new(WorkspaceUse::from_id(workspace_use).unwrap(), plugins).unwrap();
        assert_eq!(self.stored().await.unwrap().selection(), &expected);
    }
}

#[given(expr = "la organización {string} con owner {string}")]
fn organization(world: &mut PluginsWorld, _organization: String, owner: String) {
    let owner = world.account(&owner);
    let organization = OrganizationId::new(UuidV7Generator::new(SystemClock).generate());
    world.access = OnlyOwner(Some((owner, organization)));
}

#[given(expr = "que {string} eligió el uso {string} con los plugins {string}")]
#[when(expr = "{string} elige el uso {string} con los plugins {string}")]
async fn chooses(world: &mut PluginsWorld, name: String, workspace_use: String, list: String) {
    world.choose(&name, &workspace_use, plugins(&list)).await;
}

#[when(expr = "{string} elige el uso {string} sin plugins")]
async fn chooses_none(world: &mut PluginsWorld, name: String, workspace_use: String) {
    world.choose(&name, &workspace_use, Vec::new()).await;
}

#[when(expr = "{string} elige el uso {string} sin plugins sin haber visto esa elección")]
async fn chooses_blind(world: &mut PluginsWorld, name: String, workspace_use: String) {
    world.seen = 0;
    world.choose(&name, &workspace_use, Vec::new()).await;
}

#[when(expr = "{string} mira los plugins")]
async fn views(world: &mut PluginsWorld, name: String) {
    world.refused = None;
    world.view(&name).await;
}

#[then("no hay ninguna elección guardada")]
async fn nothing_chosen(world: &mut PluginsWorld) {
    assert_eq!(world.shown, None);
    assert_eq!(world.stored().await, None);
    assert!(world.choices.stored_events().is_empty());
}

#[then(expr = "la elección es el uso {string} con los plugins {string}")]
async fn choice_is(world: &mut PluginsWorld, workspace_use: String, list: String) {
    world.assert_choice(&workspace_use, plugins(&list)).await;
}

#[then(expr = "la elección es el uso {string} sin plugins")]
async fn choice_is_none(world: &mut PluginsWorld, workspace_use: String) {
    world.assert_choice(&workspace_use, Vec::new()).await;
}

#[then(expr = "se guarda el evento {string}")]
async fn event_stored(world: &mut PluginsWorld, name: String) {
    assert_eq!(PluginsChosen::NAME, name);
    let stored = world.stored().await.unwrap();
    let events = world.choices.stored_events();
    assert_eq!(events.len(), 1);
    assert_eq!(&events[0].selection, stored.selection());
}

#[then(expr = "se han guardado {int} eventos")]
fn events_stored(world: &mut PluginsWorld, count: usize) {
    assert_eq!(world.refused, None);
    assert_eq!(world.choices.stored_events().len(), count);
}

#[then(expr = "se rechaza porque {string} necesita {string}")]
fn refused_needs(world: &mut PluginsWorld, id: String, needed: String) {
    assert_eq!(
        world.refused,
        Some(Refusal::Violation(SelectionViolation::Needs {
            plugin: plugin(&id),
            needed: plugin(&needed),
        }))
    );
}

#[then(expr = "se rechaza porque {string} es para equipos")]
fn refused_for_teams(world: &mut PluginsWorld, id: String) {
    assert_eq!(
        world.refused,
        Some(Refusal::Violation(SelectionViolation::OnlyForTeams(
            plugin(&id)
        )))
    );
}

#[then("se rechaza porque no tiene permiso")]
fn refused_not_allowed(world: &mut PluginsWorld) {
    assert_eq!(world.refused, Some(Refusal::NotAllowed));
}

#[then("se rechaza porque cambió mientras tanto")]
fn refused_changed(world: &mut PluginsWorld) {
    assert_eq!(world.refused, Some(Refusal::ChangedMeanwhile));
}

#[then(expr = "la instalación lleva los plugins {string}")]
fn carries(world: &mut PluginsWorld, list: String) {
    let installed: Vec<_> = world.choices.installed().iter().collect();
    assert_eq!(installed, plugins(&list));
}

#[given(expr = "que la instalación solo lleva los plugins {string}")]
#[when(expr = "la instalación se queda solo con los plugins {string}")]
fn carries_only(world: &mut PluginsWorld, list: String) {
    let installed = InstalledPlugins::only(plugins(&list)).unwrap();
    world.choices = world.choices.on(installed);
}

#[given("que la instalación no lleva ningún plugin")]
fn carries_none(world: &mut PluginsWorld) {
    world.choices = world.choices.on(InstalledPlugins::only([]).unwrap());
}

#[when("la instalación vuelve a llevar todos los plugins")]
fn carries_all(world: &mut PluginsWorld) {
    world.choices = world.choices.on(InstalledPlugins::default());
}

#[then(expr = "una instalación solo con {string} no vale porque necesita {string}")]
fn installation_needs(_world: &mut PluginsWorld, list: String, needed: String) {
    assert_eq!(
        InstalledPlugins::only(plugins(&list)),
        Err(MissingPlugin {
            plugin: plugin(&list),
            needed: plugin(&needed),
        })
    );
}

#[then(expr = "se rechaza porque {string} no está instalado")]
fn refused_not_installed(world: &mut PluginsWorld, id: String) {
    assert_eq!(world.refused, Some(Refusal::NotInstalled(plugin(&id))));
}

async fn works(world: &PluginsWorld, id: &str) -> bool {
    IsPluginChosen::new(&world.choices)
        .execute(world.organization(), plugin(id))
        .await
        .unwrap()
}

#[then(expr = "el plugin {string} funciona para la organización")]
async fn is_working(world: &mut PluginsWorld, id: String) {
    assert!(works(world, &id).await);
}

#[then(expr = "el plugin {string} no funciona para la organización")]
async fn is_not_working(world: &mut PluginsWorld, id: String) {
    assert!(!works(world, &id).await);
}

#[given(expr = "que el plugin {string} guardó datos")]
fn stored_data(world: &mut PluginsWorld, id: String) {
    world.choices.store_data(world.organization(), plugin(&id));
}

#[when(expr = "{string} borra los datos del plugin {string}")]
async fn erases(world: &mut PluginsWorld, name: String, id: String) {
    let actor = world.account(&name);
    let ids = UuidV7Generator::new(SystemClock);
    let answer = ErasePluginData::new(&world.choices, &world.access, &SystemClock, &ids)
        .execute(actor, world.organization(), plugin(&id))
        .await;
    world.refused = match answer {
        Ok(()) => None,
        Err(ErasePluginDataError::NotAllowed) => Some(Refusal::NotAllowed),
        Err(ErasePluginDataError::InUse) => Some(Refusal::InUse),
        Err(ErasePluginDataError::Storage(error)) => panic!("{error:?}"),
    };
}

#[then(expr = "se conservan los datos de {string}")]
fn data_kept(world: &mut PluginsWorld, list: String) {
    assert_eq!(world.kept, plugins(&list));
}

#[then("no se conservan datos de plugins apagados")]
fn no_data_kept(world: &mut PluginsWorld) {
    assert_eq!(world.refused, None);
    assert_eq!(world.kept, []);
}

#[then("se rechaza porque el plugin está en uso")]
fn refused_in_use(world: &mut PluginsWorld) {
    assert_eq!(world.refused, Some(Refusal::InUse));
}

#[then(expr = "queda anotado que {string} borró los datos de {string}")]
fn erasure_noted(world: &mut PluginsWorld, name: String, id: String) {
    let account = world.account(&name);
    let events = world.choices.erased_events();
    assert_eq!(events.len(), 1);
    assert_eq!(
        (events[0].account_id, events[0].plugin),
        (account, plugin(&id))
    );
}

#[then("no queda anotado ningún borrado")]
fn no_erasure_noted(world: &mut PluginsWorld) {
    assert!(world.choices.erased_events().is_empty());
}

impl PluginsWorld {
    async fn turn(&mut self, name: &str, id: &str, project: &str, on: bool) {
        let actor = self.account(name);
        let ids = UuidV7Generator::new(SystemClock);
        let answer = TurnProjectPlugin::new(&self.choices, &self.members, &SystemClock, &ids)
            .execute(
                actor,
                self.organization(),
                self.projects[project],
                plugin(id),
                on,
            )
            .await;
        self.refused = match answer {
            Ok(plugins) => {
                self.in_project = plugins;
                None
            }
            Err(TurnProjectPluginError::NotAllowed) => Some(Refusal::NotAllowed),
            Err(TurnProjectPluginError::ProjectNotFound) => Some(Refusal::ProjectNotFound),
            Err(TurnProjectPluginError::NotPerProject) => Some(Refusal::NotPerProject(plugin(id))),
            Err(TurnProjectPluginError::NotChosen) => Some(Refusal::NotChosen),
            Err(TurnProjectPluginError::Storage(error)) => panic!("{error:?}"),
        };
    }

    fn assert_in_project(&self, on: &[Plugin], off: &[Plugin]) {
        assert_eq!(self.refused, None);
        let which = |on| {
            let known = self.in_project.iter().filter(move |one| one.on == on);
            known.map(|one| one.plugin).collect::<Vec<_>>()
        };
        assert_eq!((&*which(true), &*which(false)), (on, off));
    }
}

#[given(expr = "que {string} es admin del proyecto {string} y {string} solo miembro")]
fn has_project(world: &mut PluginsWorld, admin: String, project: String, member: String) {
    let id = ProjectId::new(UuidV7Generator::new(SystemClock).generate());
    world.projects.insert(project, id);
    for (name, permission) in [
        (admin, ProjectPermission::Allowed),
        (member, ProjectPermission::NotAllowed),
    ] {
        let account = world.account(&name);
        world.members.0.insert((id, account), permission);
    }
}

#[given(expr = "que {string} apagó {string} en el proyecto {string}")]
#[when(expr = "{string} apaga {string} en el proyecto {string}")]
async fn turns_off(world: &mut PluginsWorld, name: String, id: String, project: String) {
    world.turn(&name, &id, &project, false).await;
}

#[when(expr = "{string} enciende {string} en el proyecto {string}")]
async fn turns_on(world: &mut PluginsWorld, name: String, id: String, project: String) {
    world.turn(&name, &id, &project, true).await;
}

#[when(expr = "{string} mira los plugins del proyecto {string}")]
async fn views_project(world: &mut PluginsWorld, name: String, project: String) {
    let actor = world.account(&name);
    let answer = ViewProjectPlugins::new(&world.choices, &world.members)
        .execute(actor, world.organization(), world.projects[&project])
        .await;
    world.in_project = answer.unwrap();
}

#[then(expr = "ve encendidos {string} y ninguno apagado")]
fn all_on(world: &mut PluginsWorld, on: String) {
    world.assert_in_project(&plugins(&on), &[]);
}

#[then(expr = "ve encendidos {string} y apagados {string}")]
fn some_on(world: &mut PluginsWorld, on: String, off: String) {
    world.assert_in_project(&plugins(&on), &plugins(&off));
}

#[then(expr = "no ve ninguno encendido y ve apagados {string}")]
fn none_on(world: &mut PluginsWorld, off: String) {
    world.assert_in_project(&[], &plugins(&off));
}

#[then("el proyecto no tiene plugins que encender o apagar")]
fn nothing_in_project(world: &mut PluginsWorld) {
    world.assert_in_project(&[], &[]);
}

#[then(regex = r#"^el plugin "([^"]+)" (funciona|no funciona) en el proyecto "([^"]+)"$"#)]
async fn works_in_project(world: &mut PluginsWorld, id: String, works: String, project: String) {
    let found = IsPluginOn::new(&world.choices)
        .execute(world.organization(), world.projects[&project], plugin(&id))
        .await
        .unwrap();
    assert_eq!(found, works == "funciona");
}

#[then(expr = "queda anotado que {string} apagó {string} en el proyecto {string}")]
fn turning_noted(world: &mut PluginsWorld, name: String, id: String, project: String) {
    let account = world.account(&name);
    let events = world.choices.turned_events();
    let [event] = &events[..] else {
        panic!("one event, not {events:?}");
    };
    assert_eq!(event.organization_id, world.organization());
    assert_eq!(
        (event.account_id, event.plugin, event.project_id, event.on),
        (account, plugin(&id), world.projects[&project], false)
    );
}

#[then(expr = "se han anotado {int} cambios de plugins de proyecto")]
fn turnings_noted(world: &mut PluginsWorld, count: usize) {
    assert_eq!(world.choices.turned_events().len(), count);
}

#[then("se rechaza porque la organización no usa el plugin")]
fn refused_not_chosen(world: &mut PluginsWorld) {
    assert_eq!(world.refused, Some(Refusal::NotChosen));
}

#[then(expr = "se rechaza porque {string} no se enciende por proyecto")]
fn refused_not_per_project(world: &mut PluginsWorld, id: String) {
    assert_eq!(world.refused, Some(Refusal::NotPerProject(plugin(&id))));
}

#[then("se rechaza porque el proyecto no existe")]
fn refused_no_project(world: &mut PluginsWorld) {
    assert_eq!(world.refused, Some(Refusal::ProjectNotFound));
}

#[given(expr = "que los programas de {string} se descargan aparte")]
fn are_apart(world: &mut PluginsWorld, list: String) {
    world.programs.set_apart(plugins(&list));
}

#[then("no falta ningún programa")]
async fn none_missing(world: &mut PluginsWorld) {
    assert_eq!(world.refused, None);
    assert_eq!(world.missing().await, []);
}

#[then(expr = "falta el programa de {string}")]
async fn is_missing(world: &mut PluginsWorld, id: String) {
    assert_eq!(world.missing().await, [plugin(&id)]);
}

#[then("en el equipo no hay programas")]
fn no_programs(world: &mut PluginsWorld) {
    assert_eq!(world.programs.here(), []);
}

#[then(expr = "en el equipo están los programas de {string}")]
fn programs_here(world: &mut PluginsWorld, list: String) {
    assert_eq!(world.programs.here(), plugins(&list));
}

#[when(expr = "{string} descarga el plugin {string}")]
async fn downloads(world: &mut PluginsWorld, name: String, id: String) {
    world.download(&name, plugin(&id)).await;
}

#[given(expr = "que {string} descargó los plugins {string}")]
async fn downloaded(world: &mut PluginsWorld, name: String, list: String) {
    for plugin in plugins(&list) {
        world.download(&name, plugin).await;
        assert_eq!(world.refused, None);
    }
}

#[then(regex = r"^se ha descargado (\d+) (?:vez|veces)$")]
fn times_downloaded(world: &mut PluginsWorld, times: usize) {
    assert_eq!(world.refused, None);
    assert_eq!(world.programs.downloads(), times);
}

#[given("que lo que se descarga no es de Ceiba")]
fn not_of_ceiba(world: &mut PluginsWorld) {
    world.programs.set_not_trusted(true);
}

#[then("se rechaza porque el programa no es de fiar")]
fn refused_not_trusted(world: &mut PluginsWorld) {
    assert_eq!(world.refused, Some(Refusal::NotTrusted));
}

#[then("se rechaza porque no se pudo descargar")]
fn refused_not_downloaded(world: &mut PluginsWorld) {
    assert_eq!(world.refused, Some(Refusal::NotDownloaded));
}

#[given("que el equipo no deja borrar programas")]
fn cannot_remove(world: &mut PluginsWorld) {
    world.programs.set_stuck(true);
}

#[when("el equipo ya deja borrar programas")]
fn can_remove(world: &mut PluginsWorld) {
    world.programs.set_stuck(false);
}

#[when("se actualiza la aplicación")]
fn updated(world: &mut PluginsWorld) {
    world.programs.update();
}

#[when("se queda sin conexión")]
fn goes_offline(world: &mut PluginsWorld) {
    world.programs.set_offline(true);
}

#[when("vuelve la conexión")]
fn comes_back(world: &mut PluginsWorld) {
    world.programs.set_offline(false);
}

#[when(expr = "el programa de {string} no se puede descargar")]
fn is_not_published(world: &mut PluginsWorld, id: String) {
    world.programs.unpublish(plugin(&id));
}

/// What fails is told, and it is what stays missing.
#[when("se abre la aplicación")]
async fn application_opens(world: &mut PluginsWorld) {
    let failed = KeepPrograms::new(&world.choices, &world.programs)
        .execute()
        .await
        .unwrap();
    let failed: Vec<_> = failed.into_iter().map(|(plugin, _)| plugin).collect();
    assert_eq!(failed, world.missing().await);
}

fn main() {
    futures::executor::block_on(
        PluginsWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit("tests/features"),
    );
}
