//! What every provider is told and answers, whatever its API is like.

use ceiba_ai::application::ports::Prompt;
use ceiba_ai::domain::{Idea, IdeaKind, MAX_TITLE_LENGTH, Reply, Turn};
use serde::Deserialize;
use serde_json::{Value, json};

/// The shape asked of the answers, as a JSON Schema.
pub(crate) fn schema() -> Value {
    let kinds = IdeaKind::ALL.map(IdeaKind::id);
    let title = format!("One short line, of {MAX_TITLE_LENGTH} characters at most");
    json!({
        "type": "object",
        "properties": {
            "text": { "type": "string", "description": "The answer, in Markdown" },
            "ideas": {
                "type": "array",
                "description": "The issues you propose to create; empty if none was asked for",
                "items": {
                    "type": "object",
                    "properties": {
                        "type": { "type": "string", "enum": kinds },
                        "title": { "type": "string", "description": title },
                        "description": { "type": "string", "description": "In Markdown" },
                    },
                    "required": ["type", "title", "description"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["text", "ideas"],
        "additionalProperties": false,
    })
}

/// An earlier answer, in the shape the model gives them.
fn said(reply: &Reply) -> String {
    let ideas = reply.ideas.iter().map(|idea| {
        json!({
            "type": idea.kind.id(),
            "title": idea.title,
            "description": idea.description,
        })
    });
    json!({ "text": reply.text, "ideas": ideas.collect::<Vec<_>>() }).to_string()
}

/// What was said until now, which ends with the question.
pub(crate) fn conversation(prompt: &Prompt) -> Vec<Value> {
    let mut messages: Vec<_> = prompt
        .before
        .iter()
        .map(|turn| match turn {
            Turn::Person(text) => json!({ "role": "user", "content": text }),
            Turn::Assistant(reply) => json!({ "role": "assistant", "content": said(reply) }),
        })
        .collect();
    let last = format!(
        "<details>\n{}</details>\n\n{}",
        prompt.details, prompt.question
    );
    messages.push(json!({ "role": "user", "content": last }));
    messages
}

pub(crate) fn project(prompt: &Prompt) -> String {
    format!("<project>\n{}</project>", prompt.project)
}

#[derive(Deserialize)]
struct Written {
    text: String,
    ideas: Vec<WrittenIdea>,
}

#[derive(Deserialize)]
struct WrittenIdea {
    r#type: String,
    title: String,
    description: String,
}

/// `None` if the text does not have the shape asked for. An idea that
/// cannot be an issue is left out.
pub(crate) fn read(text: &str) -> Option<Reply> {
    let written: Written = serde_json::from_str(text).ok()?;
    let ideas = written.ideas.iter().filter_map(|idea| {
        Idea::new(
            IdeaKind::from_id(&idea.r#type)?,
            &idea.title,
            &idea.description,
        )
    });
    Some(Reply {
        ideas: ideas.collect(),
        text: written.text,
    })
}
