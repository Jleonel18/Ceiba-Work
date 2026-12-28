//! The questions of the first launch and the page «Plugins» (E11-4, D71), which
//! also erases what a plugin out of the choice had stored (E11-2, D79), and
//! the downloads of the plugins that are apart (E11-5, D93).

use super::{App, Command, Screen, Ticket};
use crate::gateway::{
    GatewayError, OrganizationPlugins, PluginChoice, PluginInfo, SavedPlugins, WorkspaceUse,
};
use crate::screens::account::Loadable;
use crate::screens::entry::{EntryForm, EntryKind};
use crate::screens::plugins::{
    Download, PluginPicker, PluginProgram, PluginsNotice, PluginsPage, Questions, Step,
};

impl App {
    /// Shows the questions, once: whoever is answering them, or is already
    /// in the form that follows, stays there.
    pub(super) fn show_questions(&mut self, form: EntryKind) -> Vec<Command> {
        if matches!(&self.screen, Screen::Questions(_))
            || matches!(&self.screen, Screen::Entry(entry) if entry.kind == form)
        {
            return Vec::new();
        }
        self.answers = None;
        self.screen = Screen::Questions(Box::new(Questions::new()));
        self.load_catalogue()
    }

    fn questions_mut(&mut self) -> Option<&mut Questions> {
        match &mut self.screen {
            Screen::Questions(questions) => Some(questions),
            _ => None,
        }
    }

    fn plugins_page_mut(&mut self) -> Option<&mut PluginsPage> {
        match &mut self.screen {
            Screen::Plugins(page) => Some(page),
            _ => None,
        }
    }

    /// What the person ticks in, on either screen; not while it is saved.
    fn picker_mut(&mut self) -> Option<&mut PluginPicker> {
        match &mut self.screen {
            Screen::Questions(questions) => Some(&mut questions.picker),
            Screen::Plugins(page) if !page.is_saving() => {
                page.notice = None;
                Some(&mut page.picker)
            }
            _ => None,
        }
    }

    fn load_catalogue(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(questions) = self.questions_mut() else {
            return Vec::new();
        };
        questions.picker.catalogue = Loadable::Loading;
        questions.loading = Some(ticket);
        vec![Command::LoadCatalogue(ticket)]
    }

    pub(super) fn catalogue_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<PluginInfo>, GatewayError>,
    ) -> Vec<Command> {
        let Some(questions) = self.questions_mut() else {
            return Vec::new();
        };
        if questions.loading != Some(ticket) {
            return Vec::new();
        }
        questions.loading = None;
        let picker = &mut questions.picker;
        match answer {
            Ok(plugins) => {
                picker.catalogue = Loadable::Loaded(plugins);
                // Answered before the catalogue came: what it suggests is
                // ticked now.
                if let Some(answered) = picker.workspace_use.take() {
                    picker.answer(answered);
                }
            }
            Err(_) => picker.catalogue = Loadable::Failed,
        }
        Vec::new()
    }

    pub(super) fn use_chosen(&mut self, workspace_use: WorkspaceUse) -> Vec<Command> {
        let local = self.is_local();
        if let Some(questions) = self.questions_mut()
            && local
            && workspace_use == WorkspaceUse::Team
        {
            questions.step = Step::TeamNeedsServer;
            return Vec::new();
        }
        if let Some(picker) = self.picker_mut() {
            picker.answer(workspace_use);
        }
        if let Some(questions) = self.questions_mut() {
            questions.step = Step::Plugins;
        }
        Vec::new()
    }

    pub(super) fn plugin_toggled(&mut self, id: &str) -> Vec<Command> {
        if let Some(picker) = self.picker_mut() {
            picker.toggle(id);
        }
        Vec::new()
    }

    /// From the plugins to the form, which keeps what was typed before.
    pub(super) fn questions_answered(&mut self) -> Vec<Command> {
        let kind = if self.is_local() {
            EntryKind::Workspace
        } else {
            EntryKind::Setup
        };
        let Some(questions) = self.questions_mut() else {
            return Vec::new();
        };
        if questions.step != Step::Plugins {
            return Vec::new();
        }
        let mut questions = questions.clone();
        let form = questions.form.take();
        // A catalogue on its way would not arrive here any more.
        if questions.loading.take().is_some() {
            questions.picker.catalogue = Loadable::Failed;
        }
        self.answers = Some(questions);
        self.screen = Screen::Entry(form.unwrap_or_else(|| EntryForm::new(kind)));
        Vec::new()
    }

    /// One step back: from the form to the plugins, and from there to the
    /// first question.
    pub(super) fn setup_back(&mut self) -> Vec<Command> {
        if let Some(questions) = self.questions_mut() {
            questions.step = Step::Use;
            return Vec::new();
        }
        let Screen::Entry(form) = &self.screen else {
            return Vec::new();
        };
        if form.is_sending() || !self.can_go_back() {
            return Vec::new();
        }
        let form = form.clone();
        let Some(mut questions) = self.answers.take() else {
            return Vec::new();
        };
        questions.form = Some(form);
        let failed = questions.picker.catalogue == Loadable::Failed;
        self.screen = Screen::Questions(Box::new(questions));
        if failed {
            self.load_catalogue()
        } else {
            Vec::new()
        }
    }

    /// Whether the form on screen came from the questions and nothing was
    /// founded yet.
    pub fn can_go_back(&self) -> bool {
        self.answers.is_some() && self.founded == Some(false)
    }

    /// What was answered before the form on screen.
    pub fn setup_use(&self) -> Option<WorkspaceUse> {
        self.answers.as_ref()?.picker.workspace_use
    }

    /// Once inside for the first time, saves what was answered.
    pub(super) fn save_answers(&mut self) -> Option<Command> {
        let answers = self.answers.take()?;
        let organization = self.organization()?;
        let ticket = self.ticket();
        self.saving_answers = Some(ticket);
        Some(Command::SavePlugins(
            ticket,
            organization,
            PluginChoice {
                workspace_use: answers.picker.workspace_use,
                chosen: answers.picker.chosen,
                revision: 0,
            },
        ))
    }

    /// What was answered at the beginning could not be saved.
    pub fn answers_not_saved(&self) -> bool {
        self.answers_not_saved
    }

    pub(super) fn load_plugins(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.plugins_page_mut() else {
            return Vec::new();
        };
        page.loading = Some(ticket);
        vec![Command::LoadPlugins(ticket, organization)]
    }

    /// «Reintentar», on either screen.
    pub(super) fn retry_plugins(&mut self) -> Vec<Command> {
        match &mut self.screen {
            Screen::Questions(questions) if questions.loading.is_none() => self.load_catalogue(),
            Screen::Plugins(page) if page.loading.is_none() => {
                page.picker.catalogue = Loadable::Loading;
                self.load_plugins()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn plugins_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<(Vec<PluginInfo>, OrganizationPlugins), GatewayError>,
    ) -> Vec<Command> {
        if !matches!(&self.screen, Screen::Plugins(page) if page.loading == Some(ticket)) {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let local = self.is_local();
        let Some(page) = self.plugins_page_mut() else {
            return Vec::new();
        };
        page.loading = None;
        match answer {
            Ok((catalogue, plugins)) => {
                let OrganizationPlugins {
                    choice,
                    kept,
                    missing,
                } = plugins;
                page.picker = PluginPicker {
                    catalogue: Loadable::Loaded(catalogue),
                    // The desktop is of one person, asked or not.
                    workspace_use: choice
                        .workspace_use
                        .or(local.then_some(WorkspaceUse::Personal)),
                    chosen: choice.chosen.clone(),
                };
                page.saved = choice;
                page.kept = kept;
                page.missing = missing;
                page.confirming = None;
            }
            Err(_) => page.picker.catalogue = Loadable::Failed,
        }
        Vec::new()
    }

    pub(super) fn save_plugins(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.plugins_page_mut() else {
            return Vec::new();
        };
        if page.is_saving() || page.is_erasing() || page.loading.is_some() || !page.has_changes() {
            return Vec::new();
        }
        page.confirming = None;
        page.pending = Some(ticket);
        page.notice = None;
        vec![Command::SavePlugins(
            ticket,
            organization,
            PluginChoice {
                workspace_use: page.picker.workspace_use,
                chosen: page.picker.chosen.clone(),
                revision: page.saved.revision,
            },
        )]
    }

    pub(super) fn plugins_saved(
        &mut self,
        ticket: Ticket,
        answer: Result<SavedPlugins, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        // Whatever is on screen by now: the downloads are not of a page.
        let mut commands = match &answer {
            Ok(saved) if ticket.0 > self.session_began => self.download_missing(&saved.missing),
            _ => Vec::new(),
        };
        if self.saving_answers == Some(ticket) {
            self.saving_answers = None;
            self.answers_not_saved = answer.is_err();
            // The page may have been opened before they were saved.
            if answer.is_ok()
                && matches!(&self.screen, Screen::Plugins(page) if !page.has_changes())
            {
                commands.extend(self.load_plugins());
            }
            return commands;
        }
        let Some(page) = self.plugins_page_mut() else {
            return commands;
        };
        if page.pending != Some(ticket) {
            return commands;
        }
        page.pending = None;
        match answer {
            Ok(SavedPlugins { choice, missing }) => {
                page.picker.chosen.clone_from(&choice.chosen);
                page.saved = choice;
                page.missing = missing;
                page.notice = Some(PluginsNotice::Saved);
                // The bell comes or goes with its plugin (E9-2), and the data
                // of one just taken out is kept.
                commands.extend(self.load_bell());
                commands.extend(self.load_kept_plugins());
                commands
            }
            Err(error) if error.code() == Some("changed_meanwhile") => {
                page.notice = Some(PluginsNotice::ChangedMeanwhile);
                self.load_plugins()
            }
            Err(error) => {
                page.notice = Some(PluginsNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }

    /// What the page «Plugins» says of the program of a plugin (E11-5).
    pub fn plugin_program(&self, id: &str) -> Option<PluginProgram> {
        match &self.screen {
            Screen::Plugins(page) => page.program(id, self.downloads.get(id).copied()),
            _ => None,
        }
    }

    fn download_missing(&mut self, missing: &[String]) -> Vec<Command> {
        missing
            .iter()
            .filter_map(|plugin| self.start_download(plugin))
            .collect()
    }

    /// Asks for the program of a plugin, unless it is already on its way.
    fn start_download(&mut self, plugin: &str) -> Option<Command> {
        let organization = self.organization()?;
        if matches!(self.downloads.get(plugin), Some(Download::Running(_))) {
            return None;
        }
        let ticket = self.ticket();
        self.downloads
            .insert(plugin.to_owned(), Download::Running(ticket));
        Some(Command::DownloadPlugin(
            ticket,
            organization,
            plugin.to_owned(),
        ))
    }

    /// «Descargar» or «Reintentar».
    pub(super) fn download_pressed(&mut self, id: &str) -> Vec<Command> {
        match self.plugin_program(id) {
            Some(PluginProgram::Missing | PluginProgram::Failed | PluginProgram::NotTrusted) => {
                self.start_download(id).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn plugin_downloaded(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let running = Download::Running(ticket);
        let Some(plugin) = self
            .downloads
            .iter()
            .find(|(_, download)| **download == running)
            .map(|(plugin, _)| plugin.clone())
        else {
            return Vec::new();
        };
        match answer {
            Ok(()) => {
                self.downloads.remove(&plugin);
                if let Some(page) = self.plugins_page_mut() {
                    page.missing.retain(|missing| *missing != plugin);
                    // A list asked before may still say it is missing.
                    if page.loading.is_some() {
                        return self.load_plugins();
                    }
                }
            }
            // Someone changed the choice.
            Err(error) if error.code() == Some("plugin_not_chosen") => {
                self.downloads.remove(&plugin);
                if let Some(page) = self.plugins_page_mut()
                    && !page.is_saving()
                    && page.saved.chosen.contains(&plugin)
                {
                    return self.load_plugins();
                }
            }
            Err(error) => {
                let failed = if error.code() == Some("plugin_not_trusted") {
                    Download::NotTrusted
                } else {
                    Download::Failed
                };
                self.downloads.insert(plugin, failed);
            }
        }
        Vec::new()
    }

    fn load_kept_plugins(&mut self) -> Option<Command> {
        let organization = self.organization()?;
        let ticket = self.ticket();
        self.plugins_page_mut()?.loading_kept = Some(ticket);
        Some(Command::LoadKeptPlugins(ticket, organization))
    }

    /// Only the plugins that keep data: what is being ticked stays. If it
    /// fails, those shown are the ones known before.
    pub(super) fn kept_plugins_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<OrganizationPlugins, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(page) = self.plugins_page_mut()
            && page.loading_kept == Some(ticket)
        {
            page.loading_kept = None;
            if let Ok(plugins) = answer {
                page.kept = plugins.kept;
            }
        }
        Vec::new()
    }

    /// Asks before erasing the data of a plugin, or takes the question back.
    pub(super) fn ask_erase_plugin_data(&mut self, plugin: Option<String>) -> Vec<Command> {
        if let Some(page) = self.plugins_page_mut()
            && !page.is_erasing()
            && !page.is_saving()
        {
            page.notice = None;
            page.confirming = plugin.filter(|id| page.kept.contains(id));
        }
        Vec::new()
    }

    pub(super) fn erase_plugin_data(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.plugins_page_mut() else {
            return Vec::new();
        };
        let Some(plugin) = page.confirming.clone() else {
            return Vec::new();
        };
        if page.is_erasing() || page.is_saving() {
            return Vec::new();
        }
        page.erasing = Some(ticket);
        // A list asked before would bring it back.
        page.loading_kept = None;
        vec![Command::ErasePluginData(ticket, organization, plugin)]
    }

    pub(super) fn plugin_data_erased(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(page) = self.plugins_page_mut() else {
            return Vec::new();
        };
        if page.erasing != Some(ticket) {
            return Vec::new();
        }
        page.erasing = None;
        let plugin = page.confirming.take();
        match answer {
            Ok(()) => {
                page.kept.retain(|id| Some(id) != plugin.as_ref());
                page.notice = Some(PluginsNotice::Erased);
                Vec::new()
            }
            // Someone chose it meanwhile.
            Err(error) if error.code() == Some("plugin_in_use") => {
                page.notice = Some(PluginsNotice::ChangedMeanwhile);
                self.load_plugins()
            }
            Err(error) => {
                page.notice = Some(PluginsNotice::Failed(error.failure()));
                Vec::new()
            }
        }
    }
}
