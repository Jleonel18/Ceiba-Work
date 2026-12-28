//! The questions and answers of the AI plugin.

use ceiba_ai::application::ports::{AiProvider, Prompt, ProviderError};
use ceiba_ai::domain::{ApiKey, Idea, IdeaKind, Model, ModelTier, Provider, Reply, Turn};
use serde::{Deserialize, Serialize};

use super::UNREADABLE;

/// One thing asked of a provider. It holds the key: it has no `Debug`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub(crate) enum AiQuestion {
    Check {
        key: String,
        model: ModelDto,
    },
    Answer {
        key: String,
        model: ModelDto,
        prompt: PromptDto,
    },
}

impl AiQuestion {
    pub(crate) fn check(key: &ApiKey, model: Model) -> Self {
        Self::Check {
            key: key.expose().to_owned(),
            model: model.into(),
        }
    }

    pub(crate) fn answer(key: &ApiKey, model: Model, prompt: &Prompt) -> Self {
        Self::Answer {
            key: key.expose().to_owned(),
            model: model.into(),
            prompt: prompt.into(),
        }
    }

    /// Asks it of `ai`. `None` if the question cannot be one.
    pub(crate) async fn ask(self, ai: &impl AiProvider) -> Option<AiAnswer> {
        let answer = match self {
            Self::Check { key, model } => {
                let (key, model) = (ApiKey::new(&key)?, model.model()?);
                ai.check(&key, model).await.map(|()| AiAnswer::Checked)
            }
            Self::Answer { key, model, prompt } => {
                let (key, model) = (ApiKey::new(&key)?, model.model()?);
                let prompt = prompt.prompt()?;
                ai.answer(&key, model, &prompt)
                    .await
                    .map(|reply| AiAnswer::Replied {
                        reply: (&reply).into(),
                    })
            }
        };
        Some(answer.unwrap_or_else(|error| AiAnswer::Failed {
            error: error.into(),
        }))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub(crate) enum AiAnswer {
    Checked,
    Replied { reply: ReplyDto },
    Failed { error: ErrorDto },
}

impl AiAnswer {
    /// What [`AiProvider::check`] answers. An answer to another question is
    /// not readable.
    pub(crate) fn checked(self) -> Result<(), ProviderError> {
        match self {
            Self::Checked => Ok(()),
            Self::Failed { error } => Err(error.into()),
            Self::Replied { .. } => Err(unreadable()),
        }
    }

    pub(crate) fn replied(self) -> Result<Reply, ProviderError> {
        match self {
            Self::Replied { reply } => reply.reply().ok_or_else(unreadable),
            Self::Failed { error } => Err(error.into()),
            Self::Checked => Err(unreadable()),
        }
    }
}

fn unreadable() -> ProviderError {
    ProviderError::Unavailable(UNREADABLE.to_owned())
}

/// [`ProviderError`] without the one that only the application can say.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "why", content = "detail", rename_all = "snake_case")]
pub(crate) enum ErrorDto {
    KeyRefused,
    NoCredit,
    RateLimited,
    Declined,
    AnswerTooLong,
    Rejected(String),
    Unavailable(String),
}

impl From<ProviderError> for ErrorDto {
    fn from(error: ProviderError) -> Self {
        match error {
            ProviderError::KeyRefused => Self::KeyRefused,
            ProviderError::NoCredit => Self::NoCredit,
            ProviderError::RateLimited => Self::RateLimited,
            ProviderError::Declined => Self::Declined,
            ProviderError::AnswerTooLong => Self::AnswerTooLong,
            ProviderError::NotDownloaded => Self::Unavailable("not downloaded".to_owned()),
            ProviderError::Rejected(detail) => Self::Rejected(detail),
            ProviderError::Unavailable(detail) => Self::Unavailable(detail),
        }
    }
}

impl From<ErrorDto> for ProviderError {
    fn from(error: ErrorDto) -> Self {
        match error {
            ErrorDto::KeyRefused => Self::KeyRefused,
            ErrorDto::NoCredit => Self::NoCredit,
            ErrorDto::RateLimited => Self::RateLimited,
            ErrorDto::Declined => Self::Declined,
            ErrorDto::AnswerTooLong => Self::AnswerTooLong,
            ErrorDto::Rejected(detail) => Self::Rejected(detail),
            ErrorDto::Unavailable(detail) => Self::Unavailable(detail),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ModelDto {
    provider: String,
    tier: String,
}

impl From<Model> for ModelDto {
    fn from(model: Model) -> Self {
        Self {
            provider: model.provider.id().to_owned(),
            tier: model.tier.id().to_owned(),
        }
    }
}

impl ModelDto {
    fn model(&self) -> Option<Model> {
        Some(Model {
            provider: Provider::from_id(&self.provider)?,
            tier: ModelTier::from_id(&self.tier)?,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct PromptDto {
    instructions: String,
    project: String,
    before: Vec<TurnDto>,
    details: String,
    question: String,
}

impl From<&Prompt> for PromptDto {
    fn from(prompt: &Prompt) -> Self {
        Self {
            instructions: prompt.instructions.to_string(),
            project: prompt.project.clone(),
            before: prompt.before.iter().map(Into::into).collect(),
            details: prompt.details.clone(),
            question: prompt.question.clone(),
        }
    }
}

impl PromptDto {
    fn prompt(self) -> Option<Prompt> {
        Some(Prompt {
            instructions: self.instructions.into(),
            project: self.project,
            before: self
                .before
                .into_iter()
                .map(TurnDto::turn)
                .collect::<Option<_>>()?,
            details: self.details,
            question: self.question,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "by", content = "said", rename_all = "snake_case")]
enum TurnDto {
    Person(String),
    Assistant(ReplyDto),
}

impl From<&Turn> for TurnDto {
    fn from(turn: &Turn) -> Self {
        match turn {
            Turn::Person(text) => Self::Person(text.clone()),
            Turn::Assistant(reply) => Self::Assistant(reply.into()),
        }
    }
}

impl TurnDto {
    fn turn(self) -> Option<Turn> {
        match self {
            Self::Person(text) => Some(Turn::Person(text)),
            Self::Assistant(reply) => reply.reply().map(Turn::Assistant),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ReplyDto {
    text: String,
    ideas: Vec<IdeaDto>,
}

#[derive(Debug, Serialize, Deserialize)]
struct IdeaDto {
    kind: String,
    title: String,
    description: String,
}

impl From<&Reply> for ReplyDto {
    fn from(reply: &Reply) -> Self {
        let ideas = reply.ideas.iter().map(|idea| IdeaDto {
            kind: idea.kind.id().to_owned(),
            title: idea.title.clone(),
            description: idea.description.clone(),
        });
        Self {
            text: reply.text.clone(),
            ideas: ideas.collect(),
        }
    }
}

impl ReplyDto {
    /// `None` if one of its ideas cannot be one.
    fn reply(self) -> Option<Reply> {
        let ideas = self.ideas.into_iter().map(|idea| {
            let kind = IdeaKind::from_id(&idea.kind)?;
            Idea::new(kind, &idea.title, &idea.description)
        });
        Some(Reply {
            ideas: ideas.collect::<Option<_>>()?,
            text: self.text,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn through<T: Serialize + for<'a> Deserialize<'a>>(value: &T) -> T {
        serde_json::from_slice(&serde_json::to_vec(value).unwrap()).unwrap()
    }

    fn reply() -> Reply {
        let ideas = IdeaKind::ALL
            .map(|kind| Idea::new(kind, "Entrar con ñ", "Con *correo*\n\ny más").unwrap());
        Reply {
            text: "Una:\n".to_owned(),
            ideas: ideas.to_vec(),
        }
    }

    #[test]
    fn every_question_arrives_as_it_left() {
        let prompt = Prompt {
            instructions: "Be brief.".into(),
            project: "Project APP\n".to_owned(),
            before: vec![
                Turn::Person("Dame ideas".to_owned()),
                Turn::Assistant(reply()),
            ],
            details: "Now it is today.\n".to_owned(),
            question: "¿Otra?".to_owned(),
        };
        let key = ApiKey::new("sk-secret").unwrap();
        for provider in Provider::ALL {
            for tier in ModelTier::ALL {
                let model = Model { provider, tier };
                let question = AiQuestion::answer(&key, model, &prompt);
                let AiQuestion::Answer {
                    key: sent_key,
                    model: sent_model,
                    prompt: sent,
                } = through(&question)
                else {
                    panic!("another question");
                };
                assert_eq!(sent_key, "sk-secret");
                assert_eq!(sent_model.model(), Some(model));
                assert_eq!(sent.prompt(), Some(prompt.clone()));
                let question = AiQuestion::check(&key, model);
                let AiQuestion::Check { key, model: sent } = through(&question) else {
                    panic!("another question");
                };
                assert_eq!((key.as_str(), sent.model()), ("sk-secret", Some(model)));
            }
        }
    }

    #[test]
    fn every_answer_arrives_as_it_left() {
        let sent = AiAnswer::Replied {
            reply: (&reply()).into(),
        };
        assert_eq!(through(&sent).replied(), Ok(reply()));
        assert_eq!(through(&AiAnswer::Checked).checked(), Ok(()));
        for error in [
            ProviderError::KeyRefused,
            ProviderError::NoCredit,
            ProviderError::RateLimited,
            ProviderError::Declined,
            ProviderError::AnswerTooLong,
            ProviderError::Rejected("status 400".to_owned()),
            ProviderError::Unavailable("status 529".to_owned()),
        ] {
            let sent = AiAnswer::Failed {
                error: error.clone().into(),
            };
            assert_eq!(through(&sent).checked(), Err(error.clone()));
            assert_eq!(through(&sent).replied(), Err(error));
        }
    }

    #[test]
    fn what_is_not_a_value_is_unreadable() {
        for idea in [
            r#"{"kind":"nope","title":"a","description":""}"#,
            r#"{"kind":"bug","title":" ","description":""}"#,
        ] {
            let text = format!(r#"{{"answer":"replied","reply":{{"text":"","ideas":[{idea}]}}}}"#);
            let answer: AiAnswer = serde_json::from_str(&text).unwrap();
            assert_eq!(answer.replied(), Err(unreadable()), "{idea}");
        }
        // The answer to another question.
        assert_eq!(AiAnswer::Checked.replied(), Err(unreadable()));
    }
}
