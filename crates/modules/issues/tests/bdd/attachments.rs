//! Step definitions of attaching files to an issue (E4-6, D82).

use ceiba_issues::application::ports::IssueRepository;
use ceiba_issues::application::{
    AttachFile, AttachFileCommand, AttachmentError, ListAttachments, ReadAttachment,
    RemoveAttachment,
};
use ceiba_issues::domain::{
    AccountId, Attachment, AttachmentId, AttachmentViolation, IssueEvent, IssueId,
};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};

use crate::comments::issue_id;
use crate::{IssuesWorld, LastOperation, Rejection, project_id};

fn account(world: &IssuesWorld, username: &str) -> AccountId {
    *world
        .accounts
        .get(username)
        .unwrap_or_else(|| panic!("no account {username:?}"))
}

fn username(world: &IssuesWorld, account: AccountId) -> String {
    world
        .accounts
        .iter()
        .find(|(_, known)| **known == account)
        .map(|(username, _)| username.clone())
        .unwrap_or_else(|| panic!("an account nobody expected"))
}

fn project_of(world: &IssuesWorld, issue: &str) -> ceiba_issues::domain::ProjectId {
    project_id(world, issue.split_once('-').map_or("", |(key, _)| key))
}

async fn attach(
    world: &mut IssuesWorld,
    username: &str,
    issue: &str,
    file_name: &str,
    content: &[u8],
) {
    let command = AttachFileCommand {
        issue: issue_id(world, issue),
        file_name,
        content,
    };
    let attached = AttachFile::new(
        &world.issues,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
        world.room_for_files,
    )
    .execute(
        account(world, username),
        world.organization,
        project_of(world, issue),
        command,
    )
    .await;
    if let Ok(attachment) = &attached {
        world.files.insert(
            file_name.to_owned(),
            (attachment.issue_id(), attachment.id()),
        );
    }
    world.attached = Some(attached.map(|_| Vec::new()).map_err(Rejection::from));
    world.last = Some(LastOperation::Attached);
}

/// The file with that name, wherever it is or was.
fn file(world: &IssuesWorld, name: &str) -> (IssueId, AttachmentId) {
    *world
        .files
        .get(name)
        .unwrap_or_else(|| panic!("no file {name:?}"))
}

fn accepted(world: &IssuesWorld) {
    let answer = world.attached.as_ref().expect("nothing was asked for");
    assert!(answer.is_ok(), "it was refused: {answer:?}");
}

// Attaching.

#[when(expr = "{string} adjunta a la tarea {string} el archivo {string} con el contenido {string}")]
async fn attaches(
    world: &mut IssuesWorld,
    username: String,
    issue: String,
    name: String,
    content: String,
) {
    attach(world, &username, &issue, &name, content.as_bytes()).await;
}

#[given(
    expr = "que {string} adjuntó a la tarea {string} el archivo {string} con el contenido {string}"
)]
async fn attached(
    world: &mut IssuesWorld,
    username: String,
    issue: String,
    name: String,
    content: String,
) {
    attach(world, &username, &issue, &name, content.as_bytes()).await;
    accepted(world);
}

#[when(
    regex = r#"^"([^"]+)" adjunta a la tarea "([^"]+)" el archivo "([^"]+)" con un contenido de tipo (\w+)$"#
)]
async fn attaches_kind(
    world: &mut IssuesWorld,
    username: String,
    issue: String,
    name: String,
    kind: String,
) {
    let content: &[u8] = match kind.as_str() {
        "PNG" => b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR",
        "JPEG" => b"\xff\xd8\xff\xe0\0\x10JFIF",
        "GIF" => b"GIF89a\x01\0\x01\0",
        "WebP" => b"RIFF\x24\0\0\0WEBPVP8 ",
        "SVG" => b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        "HTML" => b"<!doctype html><script>alert(1)</script>",
        other => panic!("no content of the kind {other:?}"),
    };
    attach(world, &username, &issue, &name, content).await;
}

#[when(regex = r#"^"([^"]+)" adjunta a la tarea "([^"]+)" un archivo con el nombre (.+)$"#)]
async fn attaches_name(world: &mut IssuesWorld, username: String, issue: String, name: String) {
    let name = match name.trim() {
        "de solo espacios" => "   ".to_owned(),
        "de 256 caracteres" => "a".repeat(256),
        "con una barra" => "carpeta/notas.txt".to_owned(),
        "con un salto de línea" => "notas\n.txt".to_owned(),
        "con texto que se lee al revés" => "foto\u{202e}gpj.exe".to_owned(),
        other => panic!("no name {other:?}"),
    };
    attach(world, &username, &issue, &name, b"Hola").await;
}

#[when(expr = "{string} adjunta a la tarea {string} un archivo de {int} bytes")]
async fn attaches_size(world: &mut IssuesWorld, username: String, issue: String, size: usize) {
    attach(world, &username, &issue, "grande.bin", &vec![7; size]).await;
}

#[given(expr = "que la tarea {string} ya tiene {int} archivos de {string}")]
async fn has_files_already(world: &mut IssuesWorld, issue: String, count: usize, username: String) {
    for number in 0..count {
        attach(
            world,
            &username,
            &issue,
            &format!("{number}.txt"),
            b"contenido",
        )
        .await;
        accepted(world);
    }
}

#[given(expr = "que los archivos de cada organización pesan como mucho {int} bytes")]
async fn room_for_files(world: &mut IssuesWorld, bytes: u64) {
    world.room_for_files = Some(bytes);
}

// Reading and removing.

async fn download(world: &mut IssuesWorld, username: &str, issue: &str, attachment: AttachmentId) {
    let read = ReadAttachment::new(&world.issues, &world.access)
        .execute(
            account(world, username),
            world.organization,
            project_of(world, issue),
            issue_id(world, issue),
            attachment,
        )
        .await;
    world.attached = Some(read.map(|(_, content)| content).map_err(Rejection::from));
    world.last = Some(LastOperation::Attached);
}

/// The issue of the scenario may be deleted, and then it has no key any
/// more: the file knows which one it was.
#[when(expr = "{string} descarga el archivo {string} de la tarea {string}")]
async fn downloads(world: &mut IssuesWorld, username: String, name: String, issue: String) {
    let (_, attachment) = file(world, &name);
    download(world, &username, &issue, attachment).await;
}

#[when(expr = "{string} descarga de la tarea {string} el archivo {string} que es de otra")]
async fn downloads_from_another(
    world: &mut IssuesWorld,
    username: String,
    issue: String,
    name: String,
) {
    let (owner, attachment) = file(world, &name);
    assert_ne!(owner, issue_id(world, &issue));
    download(world, &username, &issue, attachment).await;
}

#[when(expr = "{string} quita el archivo {string} de la tarea {string}")]
async fn removes(world: &mut IssuesWorld, username: String, name: String, issue: String) {
    let (_, attachment) = file(world, &name);
    let removed = RemoveAttachment::new(
        &world.issues,
        &world.access,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(
        account(world, &username),
        world.organization,
        project_of(world, &issue),
        issue_id(world, &issue),
        attachment,
    )
    .await;
    world.attached = Some(removed.map(|()| Vec::new()).map_err(Rejection::from));
    world.last = Some(LastOperation::Attached);
}

#[given(expr = "que {string} quitó el archivo {string} de la tarea {string}")]
async fn removed(world: &mut IssuesWorld, username: String, name: String, issue: String) {
    removes(world, username, name, issue).await;
    accepted(world);
}

#[then(expr = "recibe el contenido {string}")]
async fn receives(world: &mut IssuesWorld, content: String) {
    assert_eq!(world.attached, Some(Ok(content.into_bytes())));
}

// What is left.

/// As whoever only reads sees them.
async fn files_of(world: &IssuesWorld, issue: &str) -> Vec<Attachment> {
    ListAttachments::new(&world.issues, &world.access)
        .execute(
            account(world, "sara"),
            world.organization,
            project_of(world, issue),
            issue_id(world, issue),
        )
        .await
        .expect("the files are listed")
}

#[then(expr = "la tarea {string} tiene {int} archivos")]
async fn has_files(world: &mut IssuesWorld, issue: String, count: usize) {
    assert_eq!(files_of(world, &issue).await.len(), count);
}

#[then(expr = "la tarea {string} tiene estos archivos:")]
async fn has_these_files(world: &mut IssuesWorld, issue: String, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let seen: Vec<Vec<String>> = files_of(world, &issue)
        .await
        .iter()
        .map(|file| {
            vec![
                file.file_name().to_owned(),
                file.size().to_string(),
                if file.kind().is_image() { "sí" } else { "no" }.to_owned(),
                username(world, file.uploader_id()),
            ]
        })
        .collect();
    assert_eq!(seen, rows[1..].to_vec());
}

#[then(
    regex = r#"^el archivo "([^"]+)" de la tarea "([^"]+)" es de tipo "([^"]+)" y (tiene|no tiene) vista previa$"#
)]
async fn file_is_of(
    world: &mut IssuesWorld,
    name: String,
    issue: String,
    media_type: String,
    preview: String,
) {
    let files = files_of(world, &issue).await;
    let file = files
        .iter()
        .find(|file| file.file_name() == name)
        .unwrap_or_else(|| panic!("no file {name:?}: {files:?}"));
    assert_eq!(file.kind().media_type(), media_type);
    assert_eq!(file.kind().is_image(), preview == "tiene");
}

#[then(expr = "del archivo {string} no queda contenido")]
async fn no_content_is_left(world: &mut IssuesWorld, name: String) {
    let (issue, attachment) = file(world, &name);
    let read = world.issues.read_attachment(issue, attachment).await;
    assert_eq!(read, Ok(None));
}

#[then(expr = "el historial de archivos de la tarea {string} es:")]
async fn history_of_files(world: &mut IssuesWorld, issue: String, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let history = world
        .issues
        .history(issue_id(world, &issue), None, 100)
        .await
        .unwrap()
        .expect("the issue is seen");
    let seen: Vec<Vec<String>> = history
        .iter()
        .filter_map(|event| match event {
            IssueEvent::AttachmentAdded { file_name, .. }
            | IssueEvent::AttachmentRemoved { file_name, .. } => Some(vec![
                username(world, event.actor()),
                event.name().to_owned(),
                file_name.clone(),
            ]),
            _ => None,
        })
        .collect();
    assert_eq!(seen, rows[1..].to_vec());
}

impl From<AttachmentError> for Rejection {
    fn from(error: AttachmentError) -> Self {
        match error {
            AttachmentError::NotAllowed => Self::NotAllowed,
            AttachmentError::NotFound => Self::NotFound,
            AttachmentError::IssueNotFound => Self::IssueNotFound,
            AttachmentError::AttachmentNotFound => Self::AttachmentNotFound,
            AttachmentError::TooMany => Self::TooManyAttachments,
            AttachmentError::OrganizationFull => Self::OrganizationFull,
            AttachmentError::Violation(violation) => Self::Attachment(violation),
            AttachmentError::Storage(error) => panic!("storage failed: {error:?}"),
        }
    }
}

/// The reasons of this story, as the scenarios word them.
pub fn reason(words: &str) -> Option<Rejection> {
    use AttachmentViolation as V;
    Some(match words {
        "el archivo no se encuentra" => Rejection::AttachmentNotFound,
        "la tarea ya tiene el máximo de archivos" => Rejection::TooManyAttachments,
        "la organización no tiene sitio para más archivos" => Rejection::OrganizationFull,
        "el archivo está vacío" => Rejection::Attachment(V::Empty),
        "el archivo es demasiado grande" => Rejection::Attachment(V::TooLarge),
        "el nombre del archivo falta" => Rejection::Attachment(V::NameMissing),
        "el nombre del archivo es demasiado largo" => Rejection::Attachment(V::NameTooLong),
        "el nombre del archivo tiene algo que no se admite" => {
            Rejection::Attachment(V::NameInvalid)
        }
        _ => return None,
    })
}
