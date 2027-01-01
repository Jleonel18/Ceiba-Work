//! Acceptance tests (BDD) of the interface.
//!
//! Runs every Gherkin scenario under `tests/features/` against the state of
//! the screens (D34): the steps send the messages a person's clicks and
//! keystrokes send, and the commands run against a fake system behind the
//! `Gateway` port, without a browser.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod activation;
mod activity;
mod administration;
mod ai;
mod assistant;
mod attachments;
mod backlog;
mod board;
mod board_mode;
mod bulk;
mod columns;
mod comments;
mod csv;
mod dependencies;
mod details;
mod drag;
mod email;
mod errors;
mod founding;
mod github;
mod issues;
mod joining;
mod leaving;
mod list;
mod local;
mod notifications;
mod ownership;
mod plugins;
mod project_plugins;
mod release_notes;
mod renaming;
mod reports;
mod rules;
mod screens;
mod sprint_issues;
mod sprints;
mod steps;
mod support;
mod switching;
mod timeline;
mod versions;
mod watchers;

use std::collections::VecDeque;

use ceiba_ui::{App, Command, Language, Msg, Route, Storage, perform};
use cucumber::World;
use support::{FakeServer, MemoryClipboard, MemoryStorage};

/// State shared by the steps of one scenario.
#[derive(Debug, World)]
pub struct UiWorld {
    pub server: FakeServer,
    pub storage: MemoryStorage,
    pub clipboard: MemoryClipboard,
    /// What the browser is called, if the scenario names it.
    pub device: Option<String>,
    /// The address the interface is served from.
    pub host: String,
    /// The languages the browser prefers, in order (`navigator.languages`).
    pub browser_languages: Vec<String>,
    /// How many calls the server had received before the language changed.
    pub calls_before_language: Option<usize>,
    /// The interface, once the person opened a page.
    pub app: Option<App>,
    /// Commands waiting to be carried out.
    pub pending: VecDeque<Command>,
    /// «El servidor tarda en responder»: the requests that change something
    /// (sign in, create, join) wait in `held` until the answer arrives.
    pub slow: bool,
    /// «El servidor tarda en responder la lectura del tablero»: the reads of
    /// the workflow wait in `held` too.
    pub slow_reads: bool,
    pub held: VecDeque<Command>,
    /// «El servidor tarda en responder la lectura de las tareas»: the issues
    /// are read when asked, and their answer waits in `held_answers`, so it
    /// arrives with what the server had then.
    pub slow_issue_reads: bool,
    /// «La lectura del tablero llega tarde con lo que el servidor tenía»:
    /// the same for the reads of the workflow.
    pub slow_workflow_answers: bool,
    /// «La respuesta del movimiento llega tarde»: a move of an issue is
    /// carried out when asked, and its answer waits in `held_answers` (E4-3).
    pub slow_move_answers: bool,
    /// «El servidor tarda en responder al historial» (E4-7).
    pub slow_issue_history: bool,
    /// «El servidor tarda en responder las búsquedas» (E8-1): each search is
    /// run when asked and its answer waits in `held_answers`.
    pub slow_searches: bool,
    /// «La respuesta de los cambios en bloque llega tarde» (E8-4).
    pub slow_bulk_answers: bool,
    /// The answers of an export, a look at a file and an import wait in
    /// `held_answers` (E8-5).
    pub slow_exports: bool,
    pub slow_looks: bool,
    pub slow_imports: bool,
    /// The files the interface asked to keep, with their names (E8-5).
    pub downloads: Vec<(String, ceiba_ui::gateway::FileContent)>,
    /// «Que las descargas tardan»: the answer of a download waits in
    /// `held_answers` (E11-5).
    pub slow_downloads: bool,
    /// «El servidor tarda en responder la lectura de los miembros»: those
    /// reads wait in `held`.
    pub slow_member_reads: bool,
    /// «El código del equipo tarda en llegar»: it is read when asked, and
    /// its answer waits in `held_answers`.
    pub slow_team_code: bool,
    /// Holds the successful answer of the next watch or unwatch (E4-7).
    pub slow_watch_answers: bool,
    /// The answer of looking for a project in other organizations waits in
    /// `held_answers` (E18-3).
    pub slow_finds: bool,
    pub held_answers: VecDeque<Msg>,
    /// The column whose removal the person finished (D42).
    pub finishing: Option<ceiba_ui::gateway::StatusId>,
    /// Waits the interface asked for (`Command::Wait`): they end when the
    /// scenario says a moment passed.
    pub waits: VecDeque<Command>,
    /// What the person typed last, to check it is still there.
    pub typed_username: String,
    pub typed_password: String,
    pub typed_code: String,
    pub typed_name: String,
    pub typed_key: String,
    /// What the person typed in an entry form, field by field.
    pub typed_entry: Vec<(ceiba_ui::screens::entry::EntryField, String)>,
    /// A second window opens the local workspace after this one checks GET /server.
    pub other_window_opens: Option<String>,
}

impl Default for UiWorld {
    fn default() -> Self {
        Self {
            server: FakeServer::default(),
            storage: MemoryStorage::default(),
            clipboard: MemoryClipboard::default(),
            device: None,
            host: "ceiba.tallernorte.local".to_owned(),
            browser_languages: vec!["es-MX".to_owned(), "es".to_owned()],
            calls_before_language: None,
            app: None,
            pending: VecDeque::new(),
            slow: false,
            slow_reads: false,
            held: VecDeque::new(),
            slow_issue_reads: false,
            slow_workflow_answers: false,
            slow_move_answers: false,
            slow_issue_history: false,
            slow_searches: false,
            slow_bulk_answers: false,
            slow_exports: false,
            slow_looks: false,
            slow_imports: false,
            slow_downloads: false,
            downloads: Vec::new(),
            slow_member_reads: false,
            slow_team_code: false,
            slow_watch_answers: false,
            slow_finds: false,
            held_answers: VecDeque::new(),
            finishing: None,
            waits: VecDeque::new(),
            typed_username: String::new(),
            typed_password: String::new(),
            typed_code: String::new(),
            typed_name: String::new(),
            typed_key: String::new(),
            typed_entry: Vec::new(),
            other_window_opens: None,
        }
    }
}

impl UiWorld {
    pub fn app(&self) -> &App {
        self.app.as_ref().expect("no page was opened")
    }

    /// Goes to `route`: opens the interface there the first time, as typing
    /// an address does, and navigates afterwards.
    pub async fn go(&mut self, route: Route) {
        if self.app.is_some() {
            self.send(Msg::Navigate(route)).await;
            return;
        }
        let language = Language::choose(self.storage.language(), &self.browser_languages);
        let (mut app, commands) = App::start(self.host.clone(), route, language);
        if let Some(device) = &self.device {
            app = app.on_device(device.clone());
        }
        self.app = Some(app);
        self.pending.extend(commands);
        self.settle().await;
    }

    /// Opens the interface again in this browser, at the same address, as
    /// reloading the page does: the server and the storage stay.
    pub async fn reload(&mut self) {
        let route = self.app().route().clone();
        self.app = None;
        self.pending.clear();
        // Answers to the page that was closed never reach the new one.
        self.held_answers.clear();
        self.go(route).await;
    }

    /// Something the person did; then whatever the interface asked for runs.
    pub async fn send(&mut self, msg: Msg) {
        let app = self.app.as_mut().expect("no page was opened");
        let commands = app.update(msg);
        self.pending.extend(commands);
        self.settle().await;
    }

    /// Runs the pending commands and the ones their answers bring; a slow
    /// server holds back the requests that change something.
    pub async fn settle(&mut self) {
        while let Some(command) = self.pending.pop_front() {
            let changes = matches!(
                command,
                Command::LogIn { .. }
                    | Command::Found(..)
                    | Command::OpenWorkspace(..)
                    | Command::Register(..)
                    | Command::CreateProject(..)
                    | Command::JoinProject(..)
                    | Command::JoinOrganization(..)
                    | Command::FoundAnother(..)
                    | Command::LogOut(..)
                    | Command::RenameOrganization { .. }
                    | Command::LeaveOrganization(..)
                    | Command::ChangeOrganizationRole(..)
                    | Command::AdministerProject(..)
                    | Command::OfferOwnership(..)
                    | Command::CancelOwnershipTransfer(..)
                    | Command::AcceptOwnership(..)
                    | Command::RejectOwnership(..)
                    | Command::CloseSession(..)
                    | Command::ChangePassword { .. }
                    | Command::DeactivateAccount { .. }
                    | Command::SaveEmails { .. }
                    | Command::ChangeWorkflow(..)
                    | Command::CreateIssue(..)
                    | Command::EditIssue(..)
                    | Command::MoveIssue(..)
                    | Command::RankIssue(..)
                    | Command::DeleteIssue(..)
                    | Command::AttachFile { .. }
                    | Command::AskAi(..)
                    | Command::CreateIdea(..)
                    | Command::TurnProjectPlugin(..)
                    | Command::SaveFilter(..)
                    | Command::EditFilter(..)
                    | Command::DeleteFilter(..)
                    | Command::ChangeIssues(..)
                    | Command::DeleteIssues(..)
            );
            if let Command::Wait(..) = command {
                self.waits.push_back(command);
                continue;
            }
            if let Command::SaveExport { name, content, .. } = command {
                self.downloads.push((name, content));
                continue;
            }
            let export = matches!(command, Command::ExportIssues(..));
            let look = matches!(command, Command::PreviewImport(..));
            let import = matches!(command, Command::ImportIssues(..));
            let reads = matches!(command, Command::LoadWorkflow(..));
            let member_read = matches!(command, Command::LoadMembers(..));
            let team_code_read = matches!(command, Command::LoadTeamCode(..));
            if (self.slow && changes)
                || (self.slow_reads && reads)
                || (self.slow_member_reads && member_read)
            {
                self.held.push_back(command);
                continue;
            }
            let issue_read = matches!(command, Command::LoadIssues(..));
            let workflow_read = matches!(command, Command::LoadWorkflow(..));
            let issue_move = matches!(command, Command::MoveIssue(..) | Command::RankIssue(..));
            let history_read = matches!(command, Command::LoadIssueHistory(..));
            let search = matches!(command, Command::Search(..));
            let find = matches!(command, Command::FindProject(..));
            let download = matches!(command, Command::DownloadPlugin(..));
            let bulk = matches!(
                command,
                Command::ChangeIssues(..) | Command::DeleteIssues(..)
            );
            if let Some(msg) = perform(&self.server, &self.storage, &self.clipboard, command).await
            {
                let watch_answer =
                    self.slow_watch_answers && matches!(&msg, Msg::IssueWatchSaved(_, Ok(())));
                let slow_history_answer = self.slow_issue_history
                    && history_read
                    && matches!(&msg, Msg::IssueHistoryLoaded(_, Ok(_)));
                if (self.slow_issue_reads && issue_read)
                    || (self.slow_workflow_answers && workflow_read)
                    || (self.slow_move_answers && issue_move)
                    || watch_answer
                    || (self.slow_team_code && team_code_read)
                    || slow_history_answer
                    || (self.slow_searches && search)
                    || (self.slow_bulk_answers && bulk)
                    || (self.slow_exports && export)
                    || (self.slow_looks && look)
                    || (self.slow_imports && import)
                    || (self.slow_downloads && download)
                    || (self.slow_finds && find)
                {
                    self.held_answers.push_back(msg);
                    continue;
                }
                let app = self.app.as_mut().expect("no page was opened");
                let commands = app.update(msg);
                self.pending.extend(commands);
            }
        }
    }

    /// A moment passes: every wait the interface asked for ends.
    pub async fn pass_time(&mut self) {
        let waits: Vec<Command> = self.waits.drain(..).collect();
        for wait in waits {
            if let Command::Wait(ticket, _) = wait {
                let app = self.app.as_mut().expect("no page was opened");
                let commands = app.update(Msg::Waited(ticket));
                self.pending.extend(commands);
            }
        }
        self.settle().await;
    }

    /// The answers arrive.
    pub async fn release(&mut self) {
        self.slow = false;
        self.slow_reads = false;
        self.slow_issue_reads = false;
        self.slow_workflow_answers = false;
        self.slow_move_answers = false;
        self.slow_issue_history = false;
        self.slow_watch_answers = false;
        self.slow_member_reads = false;
        self.slow_team_code = false;
        self.slow_searches = false;
        self.slow_bulk_answers = false;
        self.slow_exports = false;
        self.slow_looks = false;
        self.slow_imports = false;
        self.slow_downloads = false;
        self.slow_finds = false;
        let answers: Vec<Msg> = self.held_answers.drain(..).collect();
        for msg in answers {
            let app = self.app.as_mut().expect("no page was opened");
            let commands = app.update(msg);
            self.pending.extend(commands);
        }
        self.pending.append(&mut self.held);
        self.settle().await;
    }
}

fn main() {
    futures::executor::block_on(
        UiWorld::cucumber()
            // A step without a definition is a failure, not a silent skip.
            .fail_on_skipped()
            // `@pendiente`: scenarios written before the part of the story
            // that makes them pass (BDD, CLAUDE.md); that part removes it.
            .filter_run_and_exit(
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features"),
                |feature, rule, scenario| {
                    !feature
                        .tags
                        .iter()
                        .chain(rule.iter().flat_map(|rule| &rule.tags))
                        .chain(&scenario.tags)
                        .any(|tag| tag == "pendiente")
                },
            ),
    );
}
