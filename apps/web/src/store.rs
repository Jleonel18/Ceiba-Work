//! Ties the state of `ceiba-ui` to Leptos: one signal holds the `App`, every
//! event of a view becomes a `Msg`, and the commands run in the background.

use ceiba_ui::screens::account::AccountPage;
use ceiba_ui::screens::create::CreateDialog;
use ceiba_ui::screens::entry::EntryForm;
use ceiba_ui::screens::found_organization::FoundOrganizationDialog;
use ceiba_ui::screens::join::JoinDialog;
use ceiba_ui::screens::join_organization::JoinOrganizationDialog;
use ceiba_ui::screens::login::LoginForm;
use ceiba_ui::screens::organization::OrganizationPage;
use ceiba_ui::screens::plugins::{PluginPicker, PluginsPage, Questions};
use ceiba_ui::screens::project::{ProjectPage, ProjectView};
use ceiba_ui::screens::projects::ProjectList;
use ceiba_ui::{App, Command, Language, Msg, Screen, Storage, perform};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::address::{self, Entry};
use crate::browser::{self, BrowserClipboard};
use crate::http::{HttpGateway, export_url};
use crate::storage::BrowserStorage;
use crate::texts::{self, Texts};

#[derive(Debug, Clone, Copy)]
pub struct Store {
    app: RwSignal<App>,
}

impl Store {
    /// Starts the interface at the address the page was opened with.
    pub fn start() -> Self {
        let route = address::route(&address::current_path());
        let language = Language::choose(BrowserStorage.language(), &preferred_languages());
        let (mut app, commands) = App::start(address::host(), route, language);
        if let Some(device) = browser::device_name() {
            app = app.on_device(device);
        }
        let store = Self {
            app: RwSignal::new(app),
        };
        store.run(commands);
        store
    }

    /// Something the person did, or an answer: updates the state, shows the
    /// route in the address bar and carries out what it asks for.
    pub fn send(self, msg: Msg) {
        let entry = if msg.is_step() {
            Entry::New
        } else {
            Entry::Replace
        };
        self.apply(msg, entry);
    }

    /// The Back or Forward button moved through the history: the address
    /// is already there, so no entry is added.
    pub fn send_from_history(self, msg: Msg) {
        self.apply(msg, Entry::Replace);
    }

    fn apply(self, msg: Msg, entry: Entry) {
        // Choosing a language changes only the words: the address bar stays
        // exactly as it is (D35).
        let keeps_address = matches!(msg, Msg::LanguageChosen(_));
        let mut commands = Vec::new();
        self.app.update(|app| commands = app.update(msg));
        if !keeps_address {
            let route = self.app.with_untracked(|app| app.route().clone());
            address::show(&route, entry);
        }
        self.run(commands);
    }

    fn run(self, commands: Vec<Command>) {
        for command in commands {
            // So is keeping a file: `perform` has no document.
            if let Command::SaveExport {
                name,
                content,
                organization,
                project,
                query,
                language,
                separator,
            } = command
            {
                let again = || export_url(&organization, &project, &query, language, separator);
                browser::save_file(&name, &content, again);
                continue;
            }
            // A wait is the shell's: `perform` has no clock.
            if let Command::Wait(ticket, millis) = command {
                set_timeout(
                    move || self.send(Msg::Waited(ticket)),
                    std::time::Duration::from_millis(u64::from(millis)),
                );
                continue;
            }
            spawn_local(async move {
                if let Some(msg) =
                    perform(&HttpGateway, &BrowserStorage, &BrowserClipboard, command).await
                {
                    self.send(msg);
                }
            });
        }
    }

    /// The words of the language chosen, tracking it (D35).
    pub fn texts(self) -> &'static Texts {
        texts::of(self.with(|app| app.language()))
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

    pub fn join_organization<R: Default>(
        self,
        read: impl FnOnce(&JoinOrganizationDialog) -> R,
    ) -> R {
        self.with(|app| app.join_organization().map(read).unwrap_or_default())
    }

    pub fn found_organization<R: Default>(
        self,
        read: impl FnOnce(&FoundOrganizationDialog) -> R,
    ) -> R {
        self.with(|app| app.found_organization().map(read).unwrap_or_default())
    }

    pub fn create<R: Default>(self, read: impl FnOnce(&CreateDialog) -> R) -> R {
        self.with(|app| app.create_dialog().map(read).unwrap_or_default())
    }

    pub fn entry<R: Default>(self, read: impl FnOnce(&EntryForm) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Entry(form) => read(form),
            _ => R::default(),
        })
    }

    pub fn questions<R: Default>(self, read: impl FnOnce(&Questions) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Questions(questions) => read(questions),
            _ => R::default(),
        })
    }

    pub fn plugins<R: Default>(self, read: impl FnOnce(&PluginsPage) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Plugins(page) => read(page),
            _ => R::default(),
        })
    }

    /// The plugins being chosen, in the questions or in their page.
    pub fn picker<R: Default>(self, read: impl FnOnce(&PluginPicker) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Questions(questions) => read(questions.picker()),
            Screen::Plugins(page) => read(page.picker()),
            _ => R::default(),
        })
    }

    pub fn account<R: Default>(self, read: impl FnOnce(&AccountPage) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Account(page) => read(page),
            _ => R::default(),
        })
    }

    pub fn organization<R: Default>(self, read: impl FnOnce(&OrganizationPage) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Organization(page) => read(page),
            _ => R::default(),
        })
    }

    /// Reads the state without tracking it: for event handlers and what a
    /// component decides once.
    pub fn peek<R>(self, read: impl FnOnce(&App) -> R) -> R {
        self.app.with_untracked(read)
    }

    /// Reads the project page without tracking it: for event handlers and
    /// what a component decides once.
    pub fn peek_project<R: Default>(self, read: impl FnOnce(&ProjectPage) -> R) -> R {
        self.app.with_untracked(|app| match app.screen() {
            Screen::Project(ProjectView::Loaded(page)) => read(page),
            _ => R::default(),
        })
    }

    pub fn project<R: Default>(self, read: impl FnOnce(&ProjectPage) -> R) -> R {
        self.with(|app| match app.screen() {
            Screen::Project(ProjectView::Loaded(page)) => read(page),
            _ => R::default(),
        })
    }

    /// The name of the organization of the session.
    pub fn organization_name(self) -> String {
        self.with(|app| {
            app.session()
                .map(|session| session.organization.name.clone())
                .unwrap_or_default()
        })
    }
}

/// The languages the browser prefers, in order (`navigator.languages`).
fn preferred_languages() -> Vec<String> {
    web_sys::window()
        .map(|window| {
            window
                .navigator()
                .languages()
                .iter()
                .filter_map(|tag| tag.as_string())
                .collect()
        })
        .unwrap_or_default()
}
