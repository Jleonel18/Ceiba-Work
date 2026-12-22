//! Scenarios of the plugins module (E11-4).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use ceiba_kernel::{IdGenerator, SystemClock, UuidV7Generator};
use ceiba_plugins::application::ports::{PluginAccess, StorageError};
use ceiba_plugins::application::{
    ChoosePlugins, ChoosePluginsCommand, ChoosePluginsError, ViewPlugins, ViewPluginsError,
};
use ceiba_plugins::domain::{
    AccountId, OrganizationId, Plugin, PluginChoice, PluginsChosen, Selection, SelectionViolation,
    WorkspaceUse,
};
use ceiba_plugins::testing::InMemoryPluginChoiceRepository;
use cucumber::{World, given, then, when};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Refusal {
    Violation(SelectionViolation),
    NotAllowed,
    ChangedMeanwhile,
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

#[derive(Debug, Default, World)]
struct PluginsWorld {
    choices: InMemoryPluginChoiceRepository,
    access: OnlyOwner,
    accounts: HashMap<String, AccountId>,
    seen: u32,
    shown: Option<PluginChoice>,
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
        let answer = ChoosePlugins::new(&self.choices, &self.access, &SystemClock, &ids)
            .execute(ChoosePluginsCommand {
                actor,
                organization: self.organization(),
                selection,
                seen_revision: self.seen,
            })
            .await;
        self.refused = match answer {
            Ok(choice) => {
                self.seen = choice.revision();
                None
            }
            Err(ChoosePluginsError::NotAllowed) => Some(Refusal::NotAllowed),
            Err(ChoosePluginsError::ChangedMeanwhile) => Some(Refusal::ChangedMeanwhile),
            Err(ChoosePluginsError::Storage(error)) => panic!("{error:?}"),
        };
    }

    async fn view(&mut self, name: &str) {
        let actor = self.account(name);
        let answer = ViewPlugins::new(&self.choices, &self.access)
            .execute(actor, self.organization())
            .await;
        match answer {
            Ok(choice) => self.shown = choice,
            Err(ViewPluginsError::NotAllowed) => self.refused = Some(Refusal::NotAllowed),
            Err(ViewPluginsError::Storage(error)) => panic!("{error:?}"),
        }
    }

    async fn stored(&mut self) -> Option<PluginChoice> {
        let owner = self.access.0.unwrap().0;
        ViewPlugins::new(&self.choices, &self.access)
            .execute(owner, self.organization())
            .await
            .unwrap()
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

fn main() {
    futures::executor::block_on(
        PluginsWorld::cucumber()
            .fail_on_skipped()
            .run_and_exit("tests/features"),
    );
}
