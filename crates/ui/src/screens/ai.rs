//! The tab «Asistente» of a project (E14-1 to E14-4, D76): the conversation
//! with the AI, and its connection, for who configures it.

use crate::app::Ticket;
use crate::gateway::{AiIdea, AiModel, AiProvider, Failure, ProjectAi};
use crate::screens::account::Loadable;

/// What is wrong with the key of the provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiKeyError {
    Missing,
    /// The provider does not accept it, or it cannot be a key.
    Refused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiNotice {
    /// Connected, or its key or its model changed.
    Connected,
    Disconnected,
    /// The provider no longer accepts the key, or it was sealed with
    /// another key of the installation: who configures it connects it again.
    KeyRefused,
    /// The account of the provider has no credit left.
    NoCredit,
    /// The provider asks to wait.
    RateLimited,
    /// The model did not want to answer that.
    Declined,
    /// The provider will not answer it, however often it is asked.
    Rejected,
    /// The answer was too long to finish.
    AnswerTooLong,
    /// The project was just created and is not ready yet.
    Preparing,
    /// The provider does not answer.
    Unavailable,
    QuestionTooLong,
    /// The program of the plugin is not on this computer (E11-5).
    NotDownloaded,
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdeaState {
    /// Nothing is created until the person says so.
    Proposed,
    Creating(Ticket),
    /// The key of the issue it became.
    Created(String),
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdeaCard {
    pub(crate) idea: AiIdea,
    pub(crate) state: IdeaState,
}

impl IdeaCard {
    pub fn idea(&self) -> &AiIdea {
        &self.idea
    }

    pub fn state(&self) -> &IdeaState {
        &self.state
    }
}

/// A question with its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    pub(crate) question: String,
    pub(crate) text: String,
    pub(crate) ideas: Vec<IdeaCard>,
    pub(crate) left_out: usize,
}

impl Exchange {
    pub fn question(&self) -> &str {
        &self.question
    }

    /// In Markdown.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn ideas(&self) -> &[IdeaCard] {
        &self.ideas
    }

    /// The issues that did not fit in what the model read.
    pub fn left_out(&self) -> usize {
        self.left_out
    }
}

/// Connecting it, or changing its key or its model. It is as good as
/// connected once saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiForm {
    /// None until one is chosen: the one in use or the first one goes.
    pub(crate) provider: Option<String>,
    pub(crate) key: String,
    /// None until one is chosen: the first one offered goes.
    pub(crate) model: Option<String>,
    pub(crate) key_error: Option<AiKeyError>,
    pub(crate) saving: Option<Ticket>,
}

/// It lives while the project is open: Ceiba keeps no conversation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiTab {
    pub(crate) state: Loadable<ProjectAi>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) form: AiForm,
    /// Its settings are open, once connected.
    pub(crate) configuring: bool,
    /// «Desconectar» asks to be confirmed.
    pub(crate) confirming: bool,
    pub(crate) disconnecting: Option<Ticket>,
    pub(crate) question: String,
    pub(crate) exchanges: Vec<Exchange>,
    /// The question on its way.
    pub(crate) asking: Option<(Ticket, String)>,
    pub(crate) notice: Option<AiNotice>,
}

impl AiTab {
    pub fn state(&self) -> &Loadable<ProjectAi> {
        &self.state
    }

    /// Whether the organization uses the plugin, as far as it is known.
    pub fn is_on(&self) -> bool {
        self.state.loaded().is_some_and(|ai| ai.on)
    }

    pub fn is_connected(&self) -> bool {
        self.state.loaded().is_some_and(|ai| ai.model.is_some())
    }

    pub fn may_configure(&self) -> bool {
        self.state.loaded().is_some_and(|ai| ai.may_configure)
    }

    /// Whether the form of its connection is on screen.
    pub fn is_configuring(&self) -> bool {
        self.may_configure() && (self.configuring || !self.is_connected())
    }

    pub fn key(&self) -> &str {
        &self.form.key
    }

    pub fn key_error(&self) -> Option<AiKeyError> {
        self.form.key_error
    }

    /// The provider the form has: the one chosen, the one in use or the
    /// first one offered.
    pub fn chosen_provider(&self) -> Option<&AiProvider> {
        let ai = self.state.loaded()?;
        let chosen = self.form.provider.as_ref().or(ai.provider.as_ref());
        let known = ai.providers.iter().find(|known| Some(&known.id) == chosen);
        known.or(ai.providers.first())
    }

    /// The model the form has: the one chosen, the one in use or the first
    /// one offered.
    pub fn chosen_model(&self) -> Option<&AiModel> {
        let ai = self.state.loaded()?;
        let models = &self.chosen_provider()?.models;
        let chosen = self.form.model.as_ref().or(ai.model.as_ref());
        let known = models.iter().find(|known| Some(&known.id) == chosen);
        known.or(models.first())
    }

    /// The model that answers.
    pub fn model(&self) -> Option<&AiModel> {
        let ai = self.state.loaded()?;
        let mut providers = ai.providers.iter();
        let provider = providers.find(|known| Some(&known.id) == ai.provider.as_ref())?;
        let mut models = provider.models.iter();
        models.find(|known| Some(&known.id) == ai.model.as_ref())
    }

    /// Whether the key it has serves for what is chosen: it only does for
    /// the provider it is of.
    pub fn keeps_key(&self) -> bool {
        let used = self.state.loaded().and_then(|ai| ai.provider.as_ref());
        used.is_some() && used == self.chosen_provider().map(|provider| &provider.id)
    }

    pub fn is_saving(&self) -> bool {
        self.form.saving.is_some()
    }

    pub fn is_confirming(&self) -> bool {
        self.confirming
    }

    pub fn is_disconnecting(&self) -> bool {
        self.disconnecting.is_some()
    }

    pub fn question(&self) -> &str {
        &self.question
    }

    pub fn exchanges(&self) -> &[Exchange] {
        &self.exchanges
    }

    /// The question whose answer is awaited.
    pub fn asking(&self) -> Option<&str> {
        self.asking.as_ref().map(|(_, question)| question.as_str())
    }

    pub fn notice(&self) -> Option<&AiNotice> {
        self.notice.as_ref()
    }
}
