//! The AI in a project: its connection (E14-2) and the conversation (E14-1,
//! E14-3, E14-4), D76.

use super::{App, Command, Route, Screen, Ticket};
use crate::gateway::{
    AiReply, AiTurn, BoardIssue, GatewayError, IssueType, NewIssue, OrganizationId, ProjectAi,
    ProjectId,
};
use crate::screens::account::Loadable;
use crate::screens::ai::{AiForm, AiKeyError, AiNotice, AiTab, Exchange, IdeaCard, IdeaState};
use crate::screens::project::{ProjectTab, ProjectView};

/// The latest exchanges sent with a question: the server tells the model no
/// more.
const EXCHANGES_SENT: usize = 10;

impl App {
    fn ai_mut(&mut self) -> Option<&mut AiTab> {
        self.project_page_mut().map(|page| &mut page.ai)
    }

    /// When a project opens on another tab: whether there is a tab
    /// «Asistente».
    pub(super) fn learn_ai(&mut self) -> Vec<Command> {
        match self.ai_mut() {
            Some(ai) if ai.loading.is_none() => self.load_ai(),
            _ => Vec::new(),
        }
    }

    pub(super) fn load_ai(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let ai = &mut page.ai;
        ai.loading = Some(ticket);
        if ai.state == Loadable::Failed {
            ai.state = Loadable::Loading;
        }
        vec![Command::LoadAi(ticket, organization, project)]
    }

    /// Without the plugin, the address of the tab leads to the board.
    fn leave_ai(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if page.tab != ProjectTab::Ai {
            return Vec::new();
        }
        let board = Route::Project(page.project.id.clone());
        self.route = board.clone();
        self.switch_tab(&board).unwrap_or_default()
    }

    pub(super) fn ai_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<ProjectAi, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(ai) = self.ai_mut() else {
            return Vec::new();
        };
        if ai.loading != Some(ticket) {
            return Vec::new();
        }
        ai.loading = None;
        match answer {
            Ok(loaded) => {
                let on = loaded.on;
                ai.state = Loadable::Loaded(loaded);
                if on { Vec::new() } else { self.leave_ai() }
            }
            Err(error) if error.code() == Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                Vec::new()
            }
            Err(_) => {
                // What is on screen stays: it is only out of date.
                if !matches!(ai.state, Loadable::Loaded(_)) {
                    ai.state = Loadable::Failed;
                }
                Vec::new()
            }
        }
    }

    // ---------- its connection (E14-2) ----------

    pub(super) fn ai_key_typed(&mut self, key: String) -> Vec<Command> {
        if let Some(ai) = self.ai_mut()
            && !ai.is_saving()
        {
            ai.form.key = key;
            ai.form.key_error = None;
        }
        Vec::new()
    }

    /// What was typed was a key of the other one: it must not reach this.
    pub(super) fn ai_provider_chosen(&mut self, provider: String) -> Vec<Command> {
        if let Some(ai) = self.ai_mut()
            && !ai.is_saving()
        {
            ai.form.provider = Some(provider);
            ai.form.key.clear();
            ai.form.key_error = None;
        }
        Vec::new()
    }

    pub(super) fn ai_model_chosen(&mut self, model: String) -> Vec<Command> {
        if let Some(ai) = self.ai_mut()
            && !ai.is_saving()
        {
            ai.form.model = Some(model);
        }
        Vec::new()
    }

    /// Opens or closes its settings; what was typed is not kept.
    pub(super) fn configure_ai(&mut self, open: bool) -> Vec<Command> {
        if let Some(ai) = self.ai_mut()
            && !ai.is_saving()
            && !ai.is_disconnecting()
        {
            ai.configuring = open;
            ai.confirming = false;
            ai.notice = None;
            ai.form = AiForm::default();
        }
        Vec::new()
    }

    pub(super) fn save_ai(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(ai) = self.ai_mut() else {
            return Vec::new();
        };
        let can_connect = ai.state.loaded().is_some_and(|ai| ai.can_connect);
        if !can_connect || !ai.is_configuring() || ai.is_saving() || ai.is_disconnecting() {
            return Vec::new();
        }
        let provider = ai.chosen_provider().map(|provider| provider.id.clone());
        let model = ai.chosen_model().map(|model| model.id.clone());
        let (Some(provider), Some(model)) = (provider, model) else {
            return Vec::new();
        };
        ai.notice = None;
        ai.confirming = false;
        let key = ai.form.key.trim().to_owned();
        // The key it has stays unless another one is typed.
        if key.is_empty() && !ai.keeps_key() {
            ai.form.key_error = Some(AiKeyError::Missing);
            return Vec::new();
        }
        ai.form.key_error = None;
        ai.form.saving = Some(ticket);
        vec![Command::ConnectAi {
            ticket,
            organization,
            provider,
            key: (!key.is_empty()).then_some(key),
            model,
        }]
    }

    pub(super) fn ai_connected(
        &mut self,
        ticket: Ticket,
        answer: Result<ProjectAi, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(ai) = self.ai_mut() else {
            return Vec::new();
        };
        if ai.form.saving != Some(ticket) {
            return Vec::new();
        }
        ai.form.saving = None;
        match answer {
            Ok(connected) => {
                ai.form = AiForm::default();
                ai.configuring = false;
                ai.notice = Some(AiNotice::Connected);
                // The answer is of the organization: whether the project
                // still uses it is asked again.
                if let Loadable::Loaded(loaded) = &mut ai.state {
                    loaded.provider = connected.provider;
                    loaded.model = connected.model;
                }
                self.load_ai()
            }
            Err(error) => {
                if matches!(error.code(), Some("ai_key_invalid" | "ai_key_refused")) {
                    ai.form.key_error = Some(AiKeyError::Refused);
                    return Vec::new();
                }
                self.ai_failed(&error)
            }
        }
    }

    pub(super) fn ask_disconnect_ai(&mut self, confirming: bool) -> Vec<Command> {
        if let Some(ai) = self.ai_mut()
            && ai.is_connected()
            && !ai.is_disconnecting()
            && !ai.is_saving()
        {
            ai.confirming = confirming;
        }
        Vec::new()
    }

    pub(super) fn disconnect_ai(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(ai) = self.ai_mut() else {
            return Vec::new();
        };
        if !ai.confirming || ai.is_disconnecting() {
            return Vec::new();
        }
        ai.disconnecting = Some(ticket);
        ai.notice = None;
        vec![Command::DisconnectAi(ticket, organization)]
    }

    pub(super) fn ai_disconnected(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(ai) = self.ai_mut() else {
            return Vec::new();
        };
        if ai.disconnecting != Some(ticket) {
            return Vec::new();
        }
        ai.disconnecting = None;
        ai.confirming = false;
        match answer {
            Ok(()) => {
                if let Loadable::Loaded(loaded) = &mut ai.state {
                    loaded.provider = None;
                    loaded.model = None;
                    ai.loading = None;
                }
                ai.configuring = false;
                ai.form = AiForm::default();
                ai.notice = Some(AiNotice::Disconnected);
                Vec::new()
            }
            Err(error) => self.ai_failed(&error),
        }
    }

    /// What went wrong, told above the conversation. If what is on screen
    /// is no longer so, it is asked for again.
    fn ai_failed(&mut self, error: &GatewayError) -> Vec<Command> {
        let notice = match error.code() {
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                return Vec::new();
            }
            Some("ai_not_connected" | "plugin_not_chosen" | "ai_no_secret_key") => {
                return self.load_ai();
            }
            Some("ai_key_refused" | "ai_key_unreadable") => AiNotice::KeyRefused,
            Some("ai_no_credit") => AiNotice::NoCredit,
            Some("ai_rate_limited") => AiNotice::RateLimited,
            Some("ai_declined") => AiNotice::Declined,
            Some("ai_rejected") => AiNotice::Rejected,
            Some("ai_answer_too_long") => AiNotice::AnswerTooLong,
            Some("workflow_not_prepared") => AiNotice::Preparing,
            Some("ai_unavailable") => AiNotice::Unavailable,
            Some("ai_question_too_long") => AiNotice::QuestionTooLong,
            Some("plugin_not_downloaded") => AiNotice::NotDownloaded,
            _ => AiNotice::Failed(error.failure()),
        };
        if let Some(ai) = self.ai_mut() {
            ai.notice = Some(notice);
        }
        if error.code() == Some("not_allowed") || error.outcome_unknown() {
            return self.load_ai();
        }
        Vec::new()
    }

    // ---------- the conversation (E14-1, E14-3, E14-4) ----------

    pub(super) fn ai_question_typed(&mut self, question: String) -> Vec<Command> {
        if let Some(ai) = self.ai_mut()
            && ai.asking.is_none()
        {
            ai.question = question;
        }
        Vec::new()
    }

    pub(super) fn ask_ai_typed(&mut self) -> Vec<Command> {
        let question = self.ai_mut().map(|ai| ai.question.clone());
        question.map_or_else(Vec::new, |question| self.ask_ai(&question))
    }

    /// Asks from anywhere in the project, such as the panel of an issue: it
    /// leads to the tab, where the answer comes. If it is not connected, the
    /// question waits there, written; while another one is answered, nothing
    /// is asked.
    pub(super) fn ask_ai_from(&mut self, question: String) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.shows_ai() || page.ai.asking.is_some() {
            return Vec::new();
        }
        let tab = Route::ProjectAi(page.project.id.clone());
        let ready = page.ai.is_connected();
        if !ready {
            page.ai.question.clone_from(&question);
        }
        // Settings left open would hide the answer.
        page.ai.configuring = false;
        page.ai.confirming = false;
        self.route = tab.clone();
        let mut commands = self.switch_tab(&tab).unwrap_or_default();
        if ready {
            commands.extend(self.ask_ai(&question));
        }
        commands
    }

    pub(super) fn ask_ai(&mut self, question: &str) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        let ai = &mut page.ai;
        let question = question.trim().to_owned();
        if question.is_empty() || !ai.is_connected() || ai.asking.is_some() {
            return Vec::new();
        }
        let latest = ai.exchanges.len().saturating_sub(EXCHANGES_SENT);
        let mut turns: Vec<_> = ai.exchanges[latest..]
            .iter()
            .flat_map(|exchange| {
                let ideas = exchange.ideas.iter().map(|card| card.idea.clone());
                [
                    AiTurn::Person(exchange.question.clone()),
                    AiTurn::Assistant {
                        text: exchange.text.clone(),
                        ideas: ideas.collect(),
                    },
                ]
            })
            .collect();
        turns.push(AiTurn::Person(question.clone()));
        if ai.question.trim() == question {
            ai.question.clear();
        }
        ai.notice = None;
        ai.asking = Some((ticket, question));
        vec![Command::AskAi(ticket, organization, project, turns)]
    }

    pub(super) fn ai_answered(
        &mut self,
        ticket: Ticket,
        answer: Result<AiReply, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(ai) = self.ai_mut() else {
            return Vec::new();
        };
        let Some((_, question)) = ai.asking.take_if(|(asked, _)| *asked == ticket) else {
            return Vec::new();
        };
        match answer {
            Ok(reply) => {
                let ideas = reply.ideas.into_iter().map(|idea| IdeaCard {
                    idea,
                    state: IdeaState::Proposed,
                });
                ai.exchanges.push(Exchange {
                    question,
                    text: reply.text,
                    ideas: ideas.collect(),
                    left_out: reply.left_out,
                });
                Vec::new()
            }
            Err(error) => {
                // It goes back to its place, to try again, unless another one
                // is being written there.
                if ai.question.trim().is_empty() {
                    ai.question = question;
                }
                self.ai_failed(&error)
            }
        }
    }

    /// Forgets the conversation, to begin another one.
    pub(super) fn forget_conversation(&mut self) -> Vec<Command> {
        if let Some(ai) = self.ai_mut()
            && ai.asking.is_none()
        {
            ai.exchanges.clear();
            ai.notice = None;
        }
        Vec::new()
    }

    // ---------- the ideas (E14-1) ----------

    /// Creates the issue of an idea, as the form of the board would.
    pub(super) fn create_idea(&mut self, exchange: usize, idea: usize) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if !page.writes() {
            return Vec::new();
        }
        let project = page.project.id.clone();
        let exchange = page.ai.exchanges.get_mut(exchange);
        let Some(card) = exchange.and_then(|exchange| exchange.ideas.get_mut(idea)) else {
            return Vec::new();
        };
        if matches!(card.state, IdeaState::Creating(_) | IdeaState::Created(_)) {
            return Vec::new();
        }
        card.state = IdeaState::Creating(ticket);
        vec![create(ticket, organization, project, card)]
    }

    pub(super) fn idea_created(
        &mut self,
        ticket: Ticket,
        project: &ProjectId,
        answer: Result<BoardIssue, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Some(ai) = self.ai_mut() {
            let mut cards = ai.exchanges.iter_mut().flat_map(|one| &mut one.ideas);
            if let Some(card) = cards.find(|card| card.state == IdeaState::Creating(ticket)) {
                card.state = match &answer {
                    Ok(issue) => IdeaState::Created(issue.key.clone()),
                    Err(error) => IdeaState::Failed(error.failure()),
                };
            }
        }
        match answer {
            // The board may have read its issues before.
            Ok(_) => self.reload_issues_if_open(project, ticket),
            Err(error) if error.outcome_unknown() => self.reload_issues_if_open(project, ticket),
            Err(error) => match error.code() {
                Some("not_allowed") => self.refresh_project(),
                Some("project_not_found") => {
                    // Unless another project was opened meanwhile.
                    let open = self.project_page_mut().map(|page| &page.project.id);
                    if open == Some(project) {
                        self.screen = Screen::Project(ProjectView::NotFound);
                    }
                    Vec::new()
                }
                _ => Vec::new(),
            },
        }
    }
}

fn create(
    ticket: Ticket,
    organization: OrganizationId,
    project: ProjectId,
    card: &IdeaCard,
) -> Command {
    let description = card.idea.description.trim();
    let issue = NewIssue {
        issue_type: match card.idea.issue_type {
            // It would need a parent; the model is not offered it.
            IssueType::Subtask => IssueType::Task,
            other => other,
        },
        title: card.idea.title.clone(),
        description: (!description.is_empty()).then(|| description.to_owned()),
        parent: None,
    };
    Command::CreateIdea(ticket, organization, project, issue)
}
