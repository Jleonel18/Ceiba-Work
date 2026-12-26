//! The dialog that keeps a file attached to an issue (E4-6, D82) or exported
//! from a project (E8-5, D89).

use ceiba_desktop::downloads::fetch;
use ceiba_desktop::texts::Texts;
use tauri::{AppHandle, Manager as _, Url};
use tauri_plugin_dialog::{DialogExt as _, MessageDialogKind};

use crate::DesktopState;
use crate::backup_menu::{path, tell};

/// Reads the file at `url`, asks where to keep it and writes it there.
pub fn save(app: &AppHandle, url: &Url, texts: &'static Texts) {
    let Some(state) = app.try_state::<DesktopState>() else {
        return;
    };
    let (router, url, app) = (state.router.clone(), url.to_string(), app.clone());
    let failed = move |app: &AppHandle, reason: &str| {
        let message = format!("{}\n\n{reason}", texts.file_not_saved);
        tell(app, MessageDialogKind::Error, message);
    };
    drop(tauri::async_runtime::spawn(async move {
        let download = match fetch(router, &url).await {
            Ok(download) => download,
            Err(status) => {
                tracing::error!(
                    http.response.status_code = status.as_u16(),
                    "reading a file to keep failed"
                );
                failed(&app, texts.file_not_read);
                return;
            }
        };
        let handle = app.clone();
        // It answers in a thread of its own, where writing may wait.
        app.dialog()
            .file()
            .set_file_name(download.name)
            .save_file(move |chosen| {
                let Some(file) = path(chosen) else { return };
                if let Err(error) = std::fs::write(&file, download.content) {
                    tracing::error!(error.message = %error, "saving a file failed");
                    failed(&handle, &error.to_string());
                }
            });
    }));
}
