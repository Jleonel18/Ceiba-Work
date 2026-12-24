use std::fmt::Write as _;

use ceiba_kernel::Language;

use super::{News, What};

/// How many things an email tells one by one; the rest are only counted.
pub const MAX_TOLD: usize = 20;

/// An email, in plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The address of the person.
    pub to: String,
    pub subject: String,
    pub body: String,
}

/// One line, whatever the text has: a title must not begin another line of
/// the email, nor another of its headers.
fn line(text: &str) -> String {
    let words = text.split(|character: char| character.is_whitespace() || character.is_control());
    words
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn told(news: &News, language: Language) -> String {
    let actor = line(&news.actor);
    let issue = format!("{} «{}»", news.issue_key, line(&news.issue_title));
    match (language, &news.what) {
        (Language::Spanish, What::Assigned) => format!("{actor} te asignó {issue}"),
        (Language::Spanish, What::Mentioned) => format!("{actor} te mencionó en {issue}"),
        (Language::Spanish, What::Commented) => format!("{actor} comentó en {issue}"),
        (Language::Spanish, What::Attached) => format!("{actor} adjuntó un archivo a {issue}"),
        (Language::Spanish, What::StatusChanged(to)) => {
            format!("{actor} pasó {issue} a «{}»", line(to))
        }
        (Language::English, What::Assigned) => format!("{actor} assigned you {issue}"),
        (Language::English, What::Mentioned) => format!("{actor} mentioned you in {issue}"),
        (Language::English, What::Commented) => format!("{actor} commented on {issue}"),
        (Language::English, What::Attached) => format!("{actor} attached a file to {issue}"),
        (Language::English, What::StatusChanged(to)) => {
            format!("{actor} moved {issue} to «{}»", line(to))
        }
    }
}

/// The email that tells `news`, the oldest first, to whoever has the address
/// `to`. `public_url` is where the people of the organization open Ceiba,
/// without a final slash. Without news there is nothing to send.
pub fn compose(
    to: &str,
    organization: &str,
    news: &[News],
    language: Language,
    public_url: &str,
) -> Option<Message> {
    let first = news.first()?;
    let organization = line(organization);
    let spanish = language == Language::Spanish;
    let subject = match news.len() {
        1 => told(first, language),
        count if spanish => format!("{count} avisos en {organization}"),
        count => format!("{count} notifications in {organization}"),
    };
    let mut body = if spanish {
        format!("Esto pasó en {organization} y aún no lo has leído:\n")
    } else {
        format!("This happened in {organization} and you have not read it yet:\n")
    };
    for one in news.iter().take(MAX_TOLD) {
        // Writing to a `String` cannot fail.
        let _ = write!(
            body,
            "\n- {}\n  {public_url}/projects/{}/issues/{}\n",
            told(one, language),
            one.project,
            one.issue
        );
    }
    let left = news.len().saturating_sub(MAX_TOLD);
    if left > 0 {
        body.push_str(&if spanish {
            format!("\nY {left} más, en la campana: {public_url}\n")
        } else {
            format!("\nAnd {left} more, in the bell: {public_url}\n")
        });
    }
    body.push_str(&if spanish {
        format!("\n--\nPara dejar de recibir estos correos: {public_url}/account\n")
    } else {
        format!("\n--\nTo stop getting these emails: {public_url}/account\n")
    });
    Some(Message {
        to: to.to_owned(),
        subject,
        body,
    })
}

/// The email whoever runs the server sends to see that it can (E15-1). It
/// is in both languages: nobody has said which one they prefer.
pub fn trial(to: &str, public_url: &str) -> Message {
    Message {
        to: to.to_owned(),
        subject: "Prueba de Ceiba Work / Ceiba Work test".to_owned(),
        body: format!(
            "Si lees esto, Ceiba ya puede enviar correos.\n\
             If you can read this, Ceiba can send email.\n\n{public_url}\n"
        ),
    }
}
