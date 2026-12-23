//! Steps of the plugins of a project (E11-3).

use ceiba_ui::gateway::GatewayError;
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::project::{ProjectPage, ProjectTab, ProjectView};
use ceiba_ui::screens::project_plugins::ProjectPluginsTab;
use ceiba_ui::{Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, refusal};

fn page(world: &UiWorld) -> &ProjectPage {
    match world.app().screen() {
        Screen::Project(ProjectView::Loaded(page)) => page,
        other => panic!("expected an open project, got {other:?}"),
    }
}

fn plugins(world: &UiWorld) -> &ProjectPluginsTab {
    assert_eq!(page(world).tab(), ProjectTab::Plugins);
    page(world).plugins()
}

#[given("que el servidor falla una vez al dar los plugins del proyecto")]
fn list_fails(world: &mut UiWorld) {
    let lost = GatewayError::Unreachable;
    world.server.fail_next(Call::ProjectPlugins, lost);
}

#[when("el servidor falla una vez al cambiar un plugin del proyecto")]
fn turn_fails(world: &mut UiWorld) {
    let lost = GatewayError::Unreachable;
    world.server.fail_next(Call::TurnProjectPlugin, lost);
}

#[when(expr = "el servidor contesta {string} al cambiar un plugin del proyecto")]
fn turn_refused(world: &mut UiWorld, code: String) {
    let call = Call::TurnProjectPlugin;
    world.server.fail_next(call, refusal(&code));
}

#[when(expr = "otro admin apaga {string} en el proyecto")]
fn someone_turns_off(world: &mut UiWorld, id: String) {
    world.server.plugins_off.borrow_mut().push(id);
}

#[when(expr = "otro admin quita a {string} del proyecto {string}")]
fn someone_removes(world: &mut UiWorld, name: String, key: String) {
    world.server.with_project(&key, |project| {
        assert!(project.members.remove(&name).is_some());
    });
}

#[when("se pierde la respuesta al cambiar un plugin del proyecto")]
fn turn_answer_lost(world: &mut UiWorld) {
    let call = Call::TurnProjectPlugin;
    world.server.lost.borrow_mut().push(call);
}

#[when(expr = "la organización deja de usar el plugin {string}")]
fn drops(world: &mut UiWorld, id: String) {
    let chosen = &mut world.server.plugins.borrow_mut().chosen;
    chosen.retain(|one| *one != id);
}

#[when(expr = "abre los plugins del proyecto {string}")]
#[when(expr = "abre la dirección de los plugins del proyecto {string}")]
async fn opens(world: &mut UiWorld, key: String) {
    let id = world.server.with_project(&key, |found| found.id.clone());
    world.go(Route::ProjectPlugins(id)).await;
}

#[when(expr = "apaga {string} en el proyecto")]
async fn turns_off(world: &mut UiWorld, id: String) {
    assert!(plugins(world).is_on(&id));
    world.send(Msg::ProjectPluginToggled(id)).await;
}

#[when(expr = "enciende {string} en el proyecto")]
async fn turns_on(world: &mut UiWorld, id: String) {
    assert!(!plugins(world).is_on(&id));
    world.send(Msg::ProjectPluginToggled(id)).await;
}

#[when("vuelve a pedir los plugins del proyecto")]
async fn retries(world: &mut UiWorld) {
    world.send(Msg::RetryPressed).await;
}

#[then("no ve la pestaña «Plugins» del proyecto")]
fn no_tab(world: &mut UiWorld) {
    assert!(!page(world).shows_plugins());
}

#[then("ve la pestaña «Plugins» del proyecto")]
fn sees_tab(world: &mut UiWorld) {
    assert!(page(world).shows_plugins());
}

#[then("ve que el proyecto ya no existe para esa persona")]
fn project_gone(world: &mut UiWorld) {
    let screen = world.app().screen();
    assert!(matches!(screen, Screen::Project(ProjectView::NotFound)));
}

#[then("ve el tablero en lugar de los plugins")]
fn board_instead(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::Board);
    let id = page(world).project().id.clone();
    assert_eq!(*world.app().route(), Route::Project(id));
}

#[then("sigue en la pestaña «Plugins» del proyecto")]
fn stays(world: &mut UiWorld) {
    assert_eq!(page(world).tab(), ProjectTab::Plugins);
}

#[then("no se piden los plugins del proyecto")]
fn not_asked(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ProjectPlugins), 0);
}

#[then(expr = "ve los plugins del proyecto {string}")]
fn sees(world: &mut UiWorld, expected: String) {
    let plugins = plugins(world);
    assert!(page(world).shows_plugins() && !plugins.is_saving());
    let seen: Vec<_> = plugins
        .list()
        .iter()
        .map(|one| {
            let on = plugins.is_on(&one.id);
            format!("{} {}", one.id, if on { "sí" } else { "no" })
        })
        .collect();
    assert_eq!(seen.join(", "), expected);
}

#[then(expr = "puede ir a configurar {string}")]
fn configurable(world: &mut UiWorld, expected: String) {
    let page = page(world);
    let ids = plugins(world).list().iter().map(|one| one.id.as_str());
    let seen: Vec<_> = ids.filter(|id| page.is_configurable(id)).collect();
    assert_eq!(seen.join(", "), expected);
}

#[then(expr = "ve que el cambio del plugin {string} no se guardó")]
fn not_saved(world: &mut UiWorld, id: String) {
    assert!(plugins(world).failure(&id).is_some());
}

#[then("ya no ve ese error")]
fn no_error(world: &mut UiWorld) {
    let plugins = plugins(world);
    let mut ids = plugins.list().iter().map(|one| &one.id);
    assert!(ids.all(|id| plugins.failure(id).is_none()));
}

#[then("ve que los plugins del proyecto no se pudieron cargar")]
fn load_failed(world: &mut UiWorld) {
    assert_eq!(*plugins(world).state(), Loadable::Failed);
}
