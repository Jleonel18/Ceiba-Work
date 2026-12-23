//! The AI plugin (E14, D76): the provider an organization is connected with
//! (`/organizations/{org}/ai`), for its owner and admins, and the questions
//! about a project (`/organizations/{org}/projects/{project}/ai`), for
//! whoever sees it.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderName, StatusCode};
use ceiba_ai::application::ports::AiProvider;
use ceiba_ai::application::{AiView, Answer, AskAboutProject, ConnectAi, DisconnectAi, ViewAi};
use ceiba_ai::domain::{
    AccountId, Idea, IdeaKind, ModelTier, OrganizationId, ProjectId, Reply, Turn,
};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::error_mapping;
use crate::json::{JsonBody, PathParams};
use crate::ports::AiPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

type NoStore = [(HeaderName, String); 1];

/// The most a question may weigh, with what was said before it: more than
/// any other body.
pub(crate) const MAX_CONVERSATION_BYTES: usize = 1024 * 1024;

/// Never the key, not even sealed.
#[derive(Serialize)]
pub(crate) struct AiResponse {
    /// Whether the organization, or the project, uses the plugin.
    on: bool,
    /// The model that answers; `null` while it is not connected.
    model: Option<&'static str>,
    /// Whether whoever asks may connect it and disconnect it.
    may_configure: bool,
    /// Whether the installation has a key to seal the provider's with:
    /// without it nothing can be connected.
    can_connect: bool,
    /// The ones to choose from, the most capable first.
    models: Vec<ModelResponse>,
}

#[derive(Serialize)]
struct ModelResponse {
    /// `best`, `balanced` or `fast`.
    id: &'static str,
    /// Which one it is today.
    name: &'static str,
}

fn account(actor: &Actor) -> AccountId {
    AccountId::new(actor.account_id.as_id())
}

fn organization_id(text: &str) -> Result<OrganizationId, ApiError> {
    Ok(OrganizationId::new(wire::organization_id(text)?.as_id()))
}

fn view<P: AiPorts>(ports: &P) -> ViewAi<'_, P::AiConnections, P::AiCore, P::KeyVault> {
    ViewAi {
        connections: ports.ai_connections(),
        core: ports.ai_core(),
        vault: ports.key_vault(),
    }
}

fn shown<P: AiPorts>(ports: &P, view: AiView) -> (NoStore, Json<AiResponse>) {
    let response = match view {
        AiView::Off => AiResponse {
            on: false,
            model: None,
            may_configure: false,
            can_connect: false,
            models: Vec::new(),
        },
        AiView::On {
            model,
            may_configure,
            can_connect,
        } => AiResponse {
            on: true,
            model: model.map(ModelTier::id),
            may_configure,
            can_connect,
            models: ModelTier::ALL
                .map(|tier| ModelResponse {
                    id: tier.id(),
                    name: ports.ai_provider().model_name(tier),
                })
                .into(),
        },
    };
    ([session::no_store()], Json(response))
}

/// `GET /organizations/{org}/ai`.
pub(crate) async fn show<P: AiPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
) -> Result<(NoStore, Json<AiResponse>), ApiError> {
    let organization = organization_id(&organization)?;
    let ports = &*state.ports;
    let found = view(ports).execute(account(&actor), organization).await?;
    Ok(shown(ports, found))
}

/// `GET /organizations/{org}/projects/{project}/ai`: the same, off if the
/// project turned it off (E11-3).
pub(crate) async fn show_in_project<P: AiPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
) -> Result<(NoStore, Json<AiResponse>), ApiError> {
    let organization = organization_id(&organization)?;
    let project = ProjectId::new(wire::project_id(&project)?.as_id());
    let ports = &*state.ports;
    let found = view(ports)
        .in_project(account(&actor), organization, project)
        .await?;
    Ok(shown(ports, found))
}

/// It has no `Debug`: it holds the key.
#[derive(Deserialize)]
pub(crate) struct ConnectRequest {
    /// Without it, the one already stored stays.
    key: Option<String>,
    model: String,
}

/// `PUT /organizations/{org}/ai`: connects it, or changes its key, its
/// model or both.
pub(crate) async fn connect<P: AiPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
    JsonBody(request): JsonBody<ConnectRequest>,
) -> Result<(NoStore, Json<AiResponse>), ApiError> {
    let organization = organization_id(&organization)?;
    let model = ModelTier::from_id(&request.model).ok_or_else(error_mapping::unknown_model)?;
    let ports = &*state.ports;
    ConnectAi {
        connections: ports.ai_connections(),
        core: ports.ai_core(),
        provider: ports.ai_provider(),
        vault: ports.key_vault(),
        clock: ports.clock(),
        ids: ports.ids(),
    }
    .execute(account(&actor), organization, request.key.as_deref(), model)
    .await?;
    let found = view(ports).execute(account(&actor), organization).await?;
    Ok(shown(ports, found))
}

/// `DELETE /organizations/{org}/ai`.
pub(crate) async fn disconnect<P: AiPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams(organization): PathParams<String>,
) -> Result<(StatusCode, NoStore), ApiError> {
    let organization = organization_id(&organization)?;
    let ports = &*state.ports;
    DisconnectAi {
        connections: ports.ai_connections(),
        core: ports.ai_core(),
        clock: ports.clock(),
        ids: ports.ids(),
    }
    .execute(account(&actor), organization)
    .await?;
    Ok((StatusCode::NO_CONTENT, [session::no_store()]))
}

#[derive(Deserialize)]
pub(crate) struct AskRequest {
    /// What was said until now, which ends with the question: Ceiba does
    /// not keep it.
    turns: Vec<TurnBody>,
}

#[derive(Deserialize)]
struct TurnBody {
    /// `person` or `assistant`.
    by: Speaker,
    text: String,
    /// Only of the assistant.
    #[serde(default)]
    ideas: Vec<IdeaBody>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Speaker {
    Person,
    Assistant,
}

#[derive(Serialize, Deserialize)]
struct IdeaBody {
    /// `epic`, `story`, `task` or `bug`.
    r#type: String,
    title: String,
    description: String,
}

impl TurnBody {
    fn said(self) -> Result<Turn, ApiError> {
        match self.by {
            Speaker::Person => Ok(Turn::Person(self.text)),
            Speaker::Assistant => {
                let ideas = self.ideas.iter().map(|idea| {
                    let kind = IdeaKind::from_id(&idea.r#type)?;
                    Idea::new(kind, &idea.title, &idea.description)
                });
                Ok(Turn::Assistant(Reply {
                    text: self.text,
                    ideas: ideas
                        .collect::<Option<_>>()
                        .ok_or_else(error_mapping::invalid_conversation)?,
                }))
            }
        }
    }
}

#[derive(Serialize)]
pub(crate) struct AnswerResponse {
    /// In Markdown.
    text: String,
    /// Issues that could be created: none has been.
    ideas: Vec<IdeaBody>,
    /// The issues of the project that did not fit in what the model read.
    left_out: usize,
}

/// `POST /organizations/{org}/projects/{project}/ai`: answers a question
/// about the project. It changes nothing.
pub(crate) async fn ask<P: AiPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    JsonBody(request): JsonBody<AskRequest>,
) -> Result<(NoStore, Json<AnswerResponse>), ApiError> {
    let organization = organization_id(&organization)?;
    let project = ProjectId::new(wire::project_id(&project)?.as_id());
    let turns = request.turns.into_iter().map(TurnBody::said);
    let turns = turns.collect::<Result<_, _>>()?;
    let ports = &*state.ports;
    let Answer { reply, left_out } = AskAboutProject {
        connections: ports.ai_connections(),
        core: ports.ai_core(),
        provider: ports.ai_provider(),
        vault: ports.key_vault(),
        clock: ports.clock(),
    }
    .execute(account(&actor), organization, project, turns)
    .await?;
    let ideas = reply.ideas.into_iter().map(|idea| IdeaBody {
        r#type: idea.kind.id().to_owned(),
        title: idea.title,
        description: idea.description,
    });
    let response = AnswerResponse {
        text: reply.text,
        ideas: ideas.collect(),
        left_out,
    };
    Ok(([session::no_store()], Json(response)))
}
