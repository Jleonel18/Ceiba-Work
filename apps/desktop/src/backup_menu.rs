//! The menu of the backups and its dialogs (E13-4, D70).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use ceiba_desktop::backups::{EXTENSION, OpenError, Workspace};
use ceiba_desktop::texts::Texts;
use tauri::AppHandle;
use tauri::menu::{Menu, SubmenuBuilder};
use tauri_plugin_dialog::{DialogExt as _, FilePath, MessageDialogButtons, MessageDialogKind};

const SAVE: &str = "backup-save";
const RESTORE: &str = "backup-restore";
const SHOW: &str = "backup-show";

/// Adds the menu to the window; on macOS, to the usual one of every
/// application, which has the shortcuts to copy and paste.
pub fn install(app: &AppHandle, workspace: Workspace, texts: &'static Texts) -> tauri::Result<()> {
    let menu = if cfg!(target_os = "macos") {
        Menu::default(app)?
    } else {
        Menu::new(app)?
    };
    menu.append(
        &SubmenuBuilder::new(app, texts.menu)
            .text(SAVE, texts.save)
            .text(RESTORE, texts.restore)
            .separator()
            .text(SHOW, texts.show_folder)
            .build()?,
    )?;
    app.set_menu(menu)?;
    app.on_menu_event(move |app, event| match event.id().as_ref() {
        SAVE => save(app, workspace.clone(), texts),
        RESTORE => restore(app, workspace.clone(), texts),
        SHOW => crate::open_with_system(workspace.backups().as_os_str()),
        _ => {}
    });
    Ok(())
}

pub fn tell(app: &AppHandle, kind: MessageDialogKind, message: String) {
    app.dialog().message(message).kind(kind).show(|_| {});
}

/// The path of what the person chose; the desktop only gets paths.
pub fn path(chosen: Option<FilePath>) -> Option<PathBuf> {
    chosen.and_then(|file| file.into_path().ok())
}

/// The ending of the files, as the dialogs filter it.
fn filter() -> [&'static str; 1] {
    [EXTENSION.rsplit('.').next().unwrap_or(EXTENSION)]
}

fn save(app: &AppHandle, workspace: Workspace, texts: &'static Texts) {
    let handle = app.clone();
    app.dialog()
        .file()
        .set_file_name(workspace.suggested_name())
        .add_filter(texts.file_kind, &filter())
        .save_file(move |chosen| {
            let Some(file) = path(chosen) else { return };
            drop(tauri::async_runtime::spawn(async move {
                match workspace.save(&file).await {
                    Ok(()) => tell(
                        &handle,
                        MessageDialogKind::Info,
                        format!("{}\n\n{}", texts.saved, file.display()),
                    ),
                    Err(error) => {
                        tracing::error!(error.message = %error, "saving a backup failed");
                        tell(
                            &handle,
                            MessageDialogKind::Error,
                            format!("{}\n\n{}", texts.save_failed, texts.reason(&error)),
                        );
                    }
                }
            }));
        });
}

fn restore(app: &AppHandle, workspace: Workspace, texts: &'static Texts) {
    let handle = app.clone();
    choose(app, workspace.backups(), texts, move |file| {
        let Some(file) = file else { return };
        let app = handle.clone();
        handle
            .dialog()
            .message(format!("{}\n\n{}", file.display(), texts.confirm_restore))
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                texts.confirm.to_owned(),
                texts.cancel.to_owned(),
            ))
            .show(move |confirmed| {
                if confirmed {
                    replace(app, workspace, texts, file, |_| {});
                }
            });
    });
}

fn choose(
    app: &AppHandle,
    backups: PathBuf,
    texts: &'static Texts,
    then: impl FnOnce(Option<PathBuf>) + Send + 'static,
) {
    app.dialog()
        .file()
        .set_directory(backups)
        .add_filter(texts.file_kind, &filter())
        .pick_file(move |chosen| then(path(chosen)));
}

/// Leaves the backup ready and opens the application again, which puts it
/// in place before opening the database. If it cannot be used, it says so
/// and then calls `refused`.
fn replace(
    app: AppHandle,
    workspace: Workspace,
    texts: &'static Texts,
    file: PathBuf,
    refused: impl FnOnce(&AppHandle) + Send + 'static,
) {
    drop(tauri::async_runtime::spawn(async move {
        match workspace.prepare_restore(&file).await {
            Ok(()) => app.request_restart(),
            Err(error) => {
                tracing::error!(error.message = %error, "restoring a backup failed");
                let message = format!("{}\n\n{}", texts.restore_failed, texts.reason(&error));
                let handle = app.clone();
                app.dialog()
                    .message(message)
                    .kind(MessageDialogKind::Error)
                    .show(move |_| refused(&handle));
            }
        }
    }));
}

/// Tells the first time a daily backup fails, and not every ten minutes.
pub fn warn_once(app: AppHandle, texts: &'static Texts) -> impl Fn(String) + Send + 'static {
    let told = AtomicBool::new(false);
    move |reason| {
        if !told.swap(true, Ordering::Relaxed) {
            tell(
                &app,
                MessageDialogKind::Warning,
                format!("{}\n\n{reason}", texts.daily_failed),
            );
        }
    }
}

/// The database did not open: it offers to restore a backup, and otherwise
/// closes the application.
pub fn offer_restore(
    app: &AppHandle,
    workspace: Workspace,
    texts: &'static Texts,
    error: &OpenError,
) {
    let handle = app.clone();
    let dialog = app.dialog();
    match error {
        OpenError::InUse => dialog
            .message(texts.in_use())
            .kind(MessageDialogKind::Error)
            .show(move |_| handle.exit(1)),
        OpenError::Data(reason) => dialog
            .message(format!(
                "{} {}\n\n{reason}",
                texts.open_failed, texts.offer_restore
            ))
            .kind(MessageDialogKind::Error)
            .buttons(MessageDialogButtons::OkCancelCustom(
                texts.choose.to_owned(),
                texts.quit.to_owned(),
            ))
            .show(move |accepted| {
                if !accepted {
                    handle.exit(1);
                    return;
                }
                let app = handle.clone();
                choose(
                    &handle,
                    workspace.backups(),
                    texts,
                    move |file| match file {
                        None => app.exit(1),
                        Some(file) => replace(app, workspace, texts, file, |app| app.exit(1)),
                    },
                );
            }),
        OpenError::Io(error) => dialog
            .message(format!("{}\n\n{error}", texts.open_failed))
            .kind(MessageDialogKind::Error)
            .show(move |_| handle.exit(1)),
    }
}
