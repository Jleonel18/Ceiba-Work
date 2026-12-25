//! Step definitions of the files of an issue in its panel (E4-6, D82).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{FileContent, GatewayError, IssueAttachment, IssueId};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::{IssueAttachmentNotice, IssuePanel};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::board::board;
use crate::support::{Call, account_of, refusal};

fn panel(world: &UiWorld) -> &IssuePanel {
    board(world)
        .panel()
        .expect("the panel of a task is not open")
}

/// From the fake server: the interface may not be open yet.
fn stored_issue(world: &UiWorld, key: &str) -> IssueId {
    let project_key = key.rsplit_once('-').expect("an issue key").0.to_owned();
    world.server.with_project(&project_key, |project| {
        let mut issues = project.issues.iter();
        let found = issues.find(|issue| issue.key == key);
        found.expect("the issue").id.clone()
    })
}

fn files(world: &UiWorld) -> &[IssueAttachment] {
    match panel(world).attachments() {
        Loadable::Loaded(attachments) => attachments,
        other => panic!("the files are not loaded: {other:?}"),
    }
}

fn file<'a>(world: &'a UiWorld, name: &str) -> &'a IssueAttachment {
    let mut files = files(world).iter();
    files.find(|one| one.file_name == name).expect("the file")
}

#[given(expr = "que {string} adjuntó {string} a la tarea {string}")]
fn attached(world: &mut UiWorld, username: String, name: String, key: String) {
    let issue = stored_issue(world, &key);
    let attachment = IssueAttachment {
        id: format!("attachment-{}", world.server.new_id()),
        uploader: account_of(&username),
        image: name.ends_with(".png"),
        file_name: name,
        size: 2048,
    };
    world
        .server
        .attachments
        .borrow_mut()
        .push((issue, attachment));
}

#[given(expr = "que el servidor rechaza el siguiente archivo con {string}")]
fn refuses(world: &mut UiWorld, code: String) {
    world.server.fail_next(Call::AttachFile, refusal(code));
}

#[given("que el servidor no responde al siguiente archivo")]
fn does_not_answer(world: &mut UiWorld) {
    let error = GatewayError::Unreachable;
    world.server.fail_next(Call::AttachFile, error);
}

#[given("que el servidor no responde al quitar el siguiente archivo")]
fn does_not_answer_removal(world: &mut UiWorld) {
    let error = GatewayError::Unreachable;
    world.server.fail_next(Call::RemoveAttachment, error);
}

#[given("que el servidor falla una vez al dar los archivos de una tarea")]
fn list_fails_once(world: &mut UiWorld) {
    let error = GatewayError::Unreachable;
    world.server.fail_next(Call::ListAttachments, error);
}

#[when(expr = "elige el archivo {string} con {string}")]
async fn chooses(world: &mut UiWorld, name: String, content: String) {
    let issue = panel(world).issue().clone();
    let content = FileContent::new(content.as_bytes());
    world
        .send(Msg::AttachmentChosen(issue, name, content))
        .await;
}

#[when(expr = "elige el archivo {string} con {string} y todavía no hay respuesta")]
async fn chooses_slowly(world: &mut UiWorld, name: String, content: String) {
    world.slow = true;
    chooses(world, name, content).await;
}

#[when(expr = "elige un archivo de {int} bytes")]
async fn chooses_large(world: &mut UiWorld, size: usize) {
    chooses(world, "grande.bin".to_owned(), "a".repeat(size)).await;
}

#[when(expr = "termina de leerse el archivo {string} elegido en la tarea {string}")]
async fn read_late(world: &mut UiWorld, name: String, key: String) {
    let issue = stored_issue(world, &key);
    let content = FileContent::new(b"Hola");
    world
        .send(Msg::AttachmentChosen(issue, name, content))
        .await;
}

#[when(expr = "pulsa «Quitar» en el archivo {string}")]
async fn presses_remove(world: &mut UiWorld, name: String) {
    let id = file(world, &name).id.clone();
    world.send(Msg::AttachmentRemovePressed(id)).await;
}

#[when("cancela quitar el archivo")]
async fn cancels(world: &mut UiWorld) {
    world.send(Msg::AttachmentRemoveCancelled).await;
}

#[when("confirma quitar el archivo")]
async fn confirms(world: &mut UiWorld) {
    world.send(Msg::AttachmentRemoveConfirmed).await;
}

#[when(expr = "alguien quita {string} desde otro sitio")]
fn removed_elsewhere(world: &mut UiWorld, name: String) {
    let mut attachments = world.server.attachments.borrow_mut();
    attachments.retain(|(_, one)| one.file_name != name);
}

#[when("pulsa «Reintentar» en el aviso de los archivos")]
async fn retries(world: &mut UiWorld) {
    world.send(Msg::RetryAttachmentsPressed).await;
}

#[then(expr = "el panel muestra los archivos {string}")]
fn shows(world: &mut UiWorld, expected: String) {
    let names = ["lucia.m", "pedro.r", "sofia.g"];
    let shown: Vec<String> = files(world)
        .iter()
        .map(|one| {
            let mut names = names.iter();
            let uploader = names.find(|name| account_of(name) == one.uploader);
            format!("{} de {}", one.file_name, uploader.expect("a member"))
        })
        .collect();
    assert_eq!(shown.join(", "), expected);
}

#[then(regex = r#"^el archivo "([^"]+)" (tiene|no tiene) vista previa$"#)]
fn has_preview(world: &mut UiWorld, name: String, has: String) {
    assert_eq!(file(world, &name).image, has == "tiene");
}

#[then(regex = r"^los archivos se han pedido (\d+) (?:vez|veces)$")]
fn asked(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::ListAttachments), times);
}

#[then("no se envía ningún archivo")]
fn sends_none(world: &mut UiWorld) {
    sent(world, 0);
}

#[then(regex = r"^se envió (\d+) archivo$")]
fn sent(world: &mut UiWorld, times: usize) {
    assert_eq!(world.server.count(Call::AttachFile), times);
    assert!(world.held.is_empty(), "{:?}", world.held);
}

#[then(
    regex = "^el panel avisa de que (no caben más archivos|la organización no tiene sitio|el archivo no cabe|el archivo está vacío|el nombre es demasiado largo|el nombre no sirve|hay que esperar un momento|no sabemos si se adjuntó el archivo|no sabemos si se quitó el archivo)$"
)]
fn says(world: &mut UiWorld, what: String) {
    let expected = match what.as_str() {
        "no caben más archivos" => IssueAttachmentNotice::TooMany,
        "la organización no tiene sitio" => IssueAttachmentNotice::OrganizationFull,
        "el archivo no cabe" => IssueAttachmentNotice::TooLarge,
        "el archivo está vacío" => IssueAttachmentNotice::Empty,
        "el nombre es demasiado largo" => IssueAttachmentNotice::NameTooLong,
        "el nombre no sirve" => IssueAttachmentNotice::NameInvalid,
        "hay que esperar un momento" => IssueAttachmentNotice::TooFast,
        "no sabemos si se adjuntó el archivo" => IssueAttachmentNotice::Unreachable,
        _ => IssueAttachmentNotice::RemovalUnreachable,
    };
    assert_eq!(panel(world).attachment_notice(), Some(expected));
}

#[then("el panel no avisa de nada sobre los archivos")]
fn says_nothing(world: &mut UiWorld) {
    assert_eq!(panel(world).attachment_notice(), None);
}

#[then("el panel avisa de que no se pudieron cargar los archivos")]
fn list_failed(world: &mut UiWorld) {
    assert_eq!(panel(world).attachments(), &Loadable::Failed);
}

#[then("el panel de la tarea sigue abierto")]
fn still_open(world: &mut UiWorld) {
    assert!(panel(world).is_attaching());
}

#[then(expr = "el panel pregunta si quitar {string}")]
fn asks_first(world: &mut UiWorld, name: String) {
    let id = file(world, &name).id.clone();
    assert_eq!(panel(world).removing(), Some(id.as_str()));
}

#[then("el panel no pregunta si quitar un archivo")]
fn does_not_ask(world: &mut UiWorld) {
    assert_eq!(panel(world).removing(), None);
}
