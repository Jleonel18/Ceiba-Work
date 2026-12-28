//! Steps of the questions of the first launch and the page «Plugins»
//! (E11-4, D71), with the data of the plugins out of the choice (E11-2, D79)
//! and the downloads of the plugins that are apart (E11-5, D93).

use ceiba_ui::gateway::{GatewayError, OrganizationRole, PluginChoice, WorkspaceUse};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::entry::EntryKind;
use ceiba_ui::screens::plugins::{
    PluginPicker, PluginProgram, PluginsNotice, PluginsPage, Questions, Step,
};
use ceiba_ui::{Msg, Route, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, DEFAULT_PASSWORD, refusal};

fn questions(world: &UiWorld) -> &Questions {
    match world.app().screen() {
        Screen::Questions(questions) => questions,
        other => panic!("expected the questions, got {other:?}"),
    }
}

fn page(world: &UiWorld) -> &PluginsPage {
    match world.app().screen() {
        Screen::Plugins(page) => page,
        other => panic!("expected the page of plugins, got {other:?}"),
    }
}

fn picker(world: &UiWorld) -> &PluginPicker {
    match world.app().screen() {
        Screen::Questions(questions) => {
            assert_eq!(questions.step(), Step::Plugins);
            questions.picker()
        }
        Screen::Plugins(page) => page.picker(),
        other => panic!("expected plugins to choose, got {other:?}"),
    }
}

fn ids(list: &str) -> Vec<String> {
    list.split(", ")
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

fn use_of(text: &str) -> WorkspaceUse {
    match text {
        "personal" | "Solo para mí" => WorkspaceUse::Personal,
        "team" | "En equipo" => WorkspaceUse::Team,
        other => panic!("unknown use {other:?}"),
    }
}

/// Answers both questions with no plugin, for the scenarios of what comes
/// after them.
async fn answer_without_plugins(world: &mut UiWorld, workspace_use: WorkspaceUse) {
    world.send(Msg::UseChosen(workspace_use)).await;
    for id in picker(world).chosen().to_vec() {
        world.send(Msg::PluginToggled(id)).await;
    }
    world.send(Msg::QuestionsAnswered).await;
    assert!(matches!(
        world.app().screen(),
        Screen::Entry(form) if matches!(form.kind(), EntryKind::Setup | EntryKind::Workspace)
    ));
}

#[when("responde que usará Ceiba en equipo, sin plugins")]
async fn answers_team(world: &mut UiWorld) {
    answer_without_plugins(world, WorkspaceUse::Team).await;
}

#[when("responde que usará Ceiba solo para sí, sin plugins")]
async fn answers_personal(world: &mut UiWorld) {
    answer_without_plugins(world, WorkspaceUse::Personal).await;
}

#[when(regex = "^responde «(Solo para mí|En equipo)»$")]
async fn answers(world: &mut UiWorld, answer: String) {
    world.send(Msg::UseChosen(use_of(&answer))).await;
}

#[when(expr = "marca el plugin {string}")]
async fn ticks(world: &mut UiWorld, id: String) {
    assert!(!picker(world).is_chosen(&id), "{id} was ticked");
    world.send(Msg::PluginToggled(id)).await;
}

#[when(expr = "quita el plugin {string}")]
async fn unticks(world: &mut UiWorld, id: String) {
    assert!(picker(world).is_chosen(&id), "{id} was not ticked");
    world.send(Msg::PluginToggled(id)).await;
}

#[when("sigue con los datos")]
async fn goes_on(world: &mut UiWorld) {
    world.send(Msg::QuestionsAnswered).await;
}

#[when("vuelve atrás")]
async fn goes_back(world: &mut UiWorld) {
    world.send(Msg::SetupBackPressed).await;
}

#[when("reintenta leer los plugins")]
async fn retries(world: &mut UiWorld) {
    world.send(Msg::RetryPluginsPressed).await;
}

#[when("abre la página Plugins")]
async fn opens_page(world: &mut UiWorld) {
    world.go(Route::Plugins).await;
}

#[when("guarda los plugins")]
async fn saves(world: &mut UiWorld) {
    world.send(Msg::SavePluginsPressed).await;
}

#[given(regex = r#"^que "([^"]*)" es (owner|miembro) y ya inició sesión en el navegador$"#)]
fn signed_in_as(world: &mut UiWorld, username: String, role: String) {
    let organization = world
        .server
        .organizations
        .borrow()
        .keys()
        .next()
        .expect("an organization")
        .clone();
    world
        .server
        .add_account(&username, &organization, DEFAULT_PASSWORD);
    world.server.with_account(&username, |account| {
        account.role = if role == "owner" {
            OrganizationRole::Owner
        } else {
            OrganizationRole::Member
        };
    });
    world.server.open_session(&username, None);
}

#[given(expr = "que la organización eligió el uso {string} con los plugins {string}")]
#[when(expr = "otra persona elige el uso {string} con los plugins {string}")]
fn chosen_elsewhere(world: &mut UiWorld, workspace_use: String, plugins: String) {
    let mut stored = world.server.plugins.borrow_mut();
    *stored = PluginChoice {
        workspace_use: Some(use_of(&workspace_use)),
        chosen: ids(&plugins),
        revision: stored.revision + 1,
    };
}

#[given(
    regex = "^que el servidor falla una vez al (dar el catálogo de plugins|guardar los plugins|borrar los datos de un plugin|descargar un plugin)$"
)]
fn fails_once(world: &mut UiWorld, what: String) {
    if what.starts_with("descargar") {
        let failed = refusal("plugin_download_failed");
        world.server.fail_next(Call::DownloadPlugin, failed);
        return;
    }
    let call = if what.starts_with("dar") {
        Call::PluginCatalogue
    } else if what.starts_with("borrar") {
        Call::ErasePluginData
    } else {
        Call::ChoosePlugins
    };
    world.server.fail_next(call, GatewayError::Unreachable);
}

#[then("ve la pregunta de cómo usará Ceiba")]
fn sees_use_question(world: &mut UiWorld) {
    assert_eq!(questions(world).step(), Step::Use);
    assert_eq!(world.app().route(), &Route::Setup);
}

#[then("ve que un equipo necesita su propio servidor")]
fn sees_team_needs_server(world: &mut UiWorld) {
    assert_eq!(questions(world).step(), Step::TeamNeedsServer);
}

#[then("ve que no se pudo leer la lista de plugins")]
fn sees_catalogue_failed(world: &mut UiWorld) {
    assert_eq!(picker(world).catalogue(), &Loadable::Failed);
}

fn assert_offered(world: &UiWorld, offered: &str, chosen: &str) {
    let picker = picker(world);
    let shown: Vec<_> = picker.offered().map(|plugin| plugin.id.clone()).collect();
    assert_eq!(shown, ids(offered));
    assert_eq!(picker.chosen(), ids(chosen));
}

#[then(expr = "ve los plugins {string} con {string} marcado")]
fn sees_plugins(world: &mut UiWorld, offered: String, chosen: String) {
    assert_offered(world, &offered, &chosen);
}

#[then(expr = "ve los plugins {string} sin ninguno marcado")]
fn sees_plugins_unticked(world: &mut UiWorld, offered: String) {
    assert_offered(world, &offered, "");
}

fn assert_saved(world: &UiWorld, workspace_use: &str, plugins: &str) {
    let stored = world.server.plugins.borrow();
    assert_eq!(stored.workspace_use, Some(use_of(workspace_use)));
    assert_eq!(stored.chosen, ids(plugins));
}

#[then(expr = "el servidor guarda el uso {string} con los plugins {string}")]
fn server_saved(world: &mut UiWorld, workspace_use: String, plugins: String) {
    assert_saved(world, &workspace_use, &plugins);
}

#[then(expr = "el servidor guarda el uso {string} sin plugins")]
fn server_saved_none(world: &mut UiWorld, workspace_use: String) {
    assert_saved(world, &workspace_use, "");
}

#[then("no se envía ninguna elección de plugins")]
fn nothing_sent(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::ChoosePlugins), 0);
}

#[then("ve el aviso de que los plugins no se guardaron")]
fn answers_lost(world: &mut UiWorld) {
    assert!(world.app().answers_not_saved());
}

#[then("ya no ve el aviso de que los plugins no se guardaron")]
fn answers_lost_gone(world: &mut UiWorld) {
    assert!(!world.app().answers_not_saved());
}

#[then(regex = "^ve el aviso de que los plugins (se guardaron|cambiaron mientras tanto)$")]
fn sees_notice(world: &mut UiWorld, which: String) {
    let expected = if which == "se guardaron" {
        PluginsNotice::Saved
    } else {
        PluginsNotice::ChangedMeanwhile
    };
    assert_eq!(page(world).notice(), Some(expected));
}

#[then("no hay cambios que guardar")]
fn no_changes(world: &mut UiWorld) {
    assert!(!page(world).has_changes());
}

#[then("ve la página Plugins sin nada elegido")]
fn page_unanswered(world: &mut UiWorld) {
    assert_eq!(page(world).picker().workspace_use(), None);
    assert_eq!(page(world).picker().offered().count(), 0);
}

#[given(expr = "que los plugins {string} guardaron datos")]
fn stored_data(world: &mut UiWorld, list: String) {
    *world.server.plugin_data.borrow_mut() = ids(&list);
}

#[when(expr = "pide borrar los datos de {string}")]
async fn asks_erase(world: &mut UiWorld, id: String) {
    world.send(Msg::ErasePluginDataPressed(id.clone())).await;
    assert!(page(world).is_confirming(&id));
}

#[when("confirma que se borren")]
async fn confirms_erase(world: &mut UiWorld) {
    world.send(Msg::ErasePluginDataConfirmed).await;
}

#[when("se arrepiente de borrarlos")]
async fn keeps_data(world: &mut UiWorld) {
    world.send(Msg::ErasePluginDataCancelled).await;
    world.send(Msg::ErasePluginDataConfirmed).await;
    assert_eq!(world.server.count(Call::ErasePluginData), 0);
}

#[then(expr = "ve que conservan datos los plugins {string}")]
fn sees_kept(world: &mut UiWorld, list: String) {
    assert_eq!(page(world).kept(), ids(&list));
}

#[then("no ve plugins que conserven datos")]
fn sees_none_kept(world: &mut UiWorld) {
    assert!(page(world).kept().is_empty());
}

#[then("ve el aviso de que los datos se borraron")]
fn sees_erased(world: &mut UiWorld) {
    assert_eq!(page(world).notice(), Some(PluginsNotice::Erased));
}

#[then("ve el aviso de que los datos no se borraron")]
fn sees_not_erased(world: &mut UiWorld) {
    assert!(matches!(
        page(world).notice(),
        Some(PluginsNotice::Failed(_))
    ));
}

#[then("ve el enlace para conectar su asistente")]
fn sees_connect_link(world: &mut UiWorld) {
    assert!(page(world).connects_assistants());
}

#[then("no ve el enlace para conectar su asistente")]
fn no_connect_link(world: &mut UiWorld) {
    assert!(!page(world).connects_assistants());
}

#[given(expr = "que los programas de {string} se descargan aparte")]
fn downloaded_apart(world: &mut UiWorld, list: String) {
    *world.server.apart.borrow_mut() = ids(&list);
}

#[given("que las descargas tardan")]
fn slow_downloads(world: &mut UiWorld) {
    world.slow_downloads = true;
}

#[given("que lo que se descarga una vez no es de Ceiba")]
fn not_from_ceiba(world: &mut UiWorld) {
    let refused = refusal("plugin_not_trusted");
    world.server.fail_next(Call::DownloadPlugin, refused);
}

#[when(expr = "pide descargar {string}")]
async fn asks_download(world: &mut UiWorld, id: String) {
    world.send(Msg::DownloadPluginPressed(id)).await;
}

#[when("termina la descarga")]
async fn download_ends(world: &mut UiWorld) {
    world.release().await;
}

/// The plugins of the page that say `program` of theirs, in its order.
fn saying(world: &UiWorld, program: PluginProgram) -> Vec<String> {
    let offered = page(world).picker().offered();
    offered
        .map(|plugin| plugin.id.clone())
        .filter(|id| world.app().plugin_program(id) == Some(program))
        .collect()
}

#[then(expr = "ve que se descargan al guardar {string}")]
fn sees_downloads_on_save(world: &mut UiWorld, list: String) {
    assert_eq!(saying(world, PluginProgram::OnSave), ids(&list));
}

#[then(expr = "ve que se está descargando {string}")]
fn sees_downloading(world: &mut UiWorld, list: String) {
    assert_eq!(saying(world, PluginProgram::Running), ids(&list));
}

#[then(expr = "ve que no se pudo descargar {string}")]
fn sees_download_failed(world: &mut UiWorld, list: String) {
    assert_eq!(saying(world, PluginProgram::Failed), ids(&list));
}

#[then(expr = "ve que lo descargado de {string} no es de fiar")]
fn sees_not_trusted(world: &mut UiWorld, list: String) {
    assert_eq!(saying(world, PluginProgram::NotTrusted), ids(&list));
}

#[then(expr = "ve que falta descargar {string}")]
fn sees_missing(world: &mut UiWorld, list: String) {
    assert_eq!(saying(world, PluginProgram::Missing), ids(&list));
}

/// Nothing of a plugin still to download; the hint of those not chosen stays.
#[then("no ve plugins por descargar")]
fn nothing_to_download(world: &mut UiWorld) {
    for program in [
        PluginProgram::Missing,
        PluginProgram::Running,
        PluginProgram::Failed,
        PluginProgram::NotTrusted,
    ] {
        assert_eq!(saying(world, program), ids(""), "{program:?}");
    }
}

#[then(expr = "el servidor descargó los programas de {string}")]
fn server_downloaded(world: &mut UiWorld, list: String) {
    assert_eq!(*world.server.downloaded.borrow(), ids(&list));
}

#[then("no se ha pedido ninguna descarga")]
fn no_download_asked(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::DownloadPlugin), 0);
}
