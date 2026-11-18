//! Ties the state of `ceiba-ui` to Leptos: one signal holds the `App`, every
//! event of a view becomes a `Msg`, and the commands run in the background.

use ceiba_ui::screens::create::CreateDialog;
use ceiba_ui::screens::join::JoinDialog;
use ceiba_ui::screens::login::LoginForm;
use ceiba_ui::screens::projects::ProjectList;
use ceiba_ui::{App, Command, Msg, Screen, perform};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::address;
use crate::http::HttpGateway;
use crate::storage::BrowserStorage;

#[derive(Debug, Clone, Copy)]
pub struct Store {
    app: RwSignal<App>,
}

impl Store {
    /// Starts the interface at the address the page was opened with.
    pub fn start() -> Self {
        let route = address::route(&address::current_path());
        let (app, commands) = App::start(address::host(), route);
        let store = Self {
            app: RwSignal::new(app),
        };
        store.run(commands);
        store
    }

    /// Something the person did, or an answer: updates the state, shows the
    /// route in the address bar and carries out what it asks for.
    pub fn send(self, msg: Msg) {
        let mut commands = Vec::new();
        self.app.update(|app| commands = app.update(msg));
        let route = self.app.with_untracked(|app| app.route().clone());
        address::show(&route);
        self.run(commands);
    }

    fn run(self, commands: Vec<Command>) {
        for command in commands {
            spawn_local(async move {
                if let Some(msg) = perform(&HttpGateway, &BrowserStorage, command).await {
                    self.send(msg);
                }
            });
        }
    }

    /// Reads the state, tracking it.
    pub fn with<R>(self, read: impl FnOnce(&App) -> R) -> R {
        self.app.with(read)
    }

    pub fn login<R: Default>(self, read: impl FnOnce(&LoginForm) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Login(form) => read(form),
            _ => R::default(),
        })
    }

    pub fn list<R: Default>(self, read: impl FnOnce(&ProjectList) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Projects(list) => read(list),
            _ => R::default(),
        })
    }

    pub fn join<R: Default>(self, read: impl FnOnce(&JoinDialog) -> R) -> R {
        self.with(|app| app.join_dialog().map(read).unwrap_or_default())
    }

    pub fn create<R: Default>(self, read: impl FnOnce(&CreateDialog) -> R) -> R {
        self.with(|app| app.create_dialog().map(read).unwrap_or_default())
    }
}
