//! The [`Mailer`] of the email plugin over SMTP (E15-1, D75), with the mail
//! server of whoever runs the installation.

use std::fmt;
use std::time::Duration;

use ceiba_email::application::ports::{MailError, Mailer};
use ceiba_email::domain::Message;
use ceiba_kernel::{IdGenerator as _, SystemClock, UuidV7Generator};
use lettre::address::Address;
use lettre::message::Mailbox;
use lettre::message::header::{ContentType, Header, HeaderName, HeaderValue};
use lettre::transport::smtp::Error as SmtpError;
use lettre::transport::smtp::extension::ClientId;
use lettre::{AsyncSmtpTransport, AsyncTransport as _, Tokio1Executor};
use url::Url;

/// How long each step of a delivery may take.
const TIMEOUT: Duration = Duration::from_secs(20);

/// Why a mail server cannot be used. It never holds the URL, which may have
/// a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidMailSettings {
    /// Not `smtps://` nor `smtp://` with a host, or with something else.
    Url,
    /// A user and a password over a connection that is not encrypted.
    PasswordInTheClear,
    /// Not an email address, with or without a name.
    From,
}

/// Sends each email over a connection of its own: they are few, and nothing
/// is left open that the mail server could close meanwhile.
#[derive(Clone)]
pub struct SmtpMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

/// Without the transport, which holds the password.
impl fmt::Debug for SmtpMailer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SmtpMailer(<hidden>)")
    }
}

impl SmtpMailer {
    /// `url` is one of:
    ///
    /// - `smtps://user:password@host`: encrypted from the start (port 465).
    /// - `smtp://user:password@host`: encrypted with STARTTLS, or nothing is
    ///   sent (port 587).
    /// - `smtp://host?tls=none`: not encrypted, for a mail server on the
    ///   same machine or private network, so without a password (port 25).
    ///
    /// The certificate is checked in the first two. What a user or a
    /// password has that a URL cannot is written with `%`.
    ///
    /// `from` is who the emails are from: an address, or `Name <address>`.
    pub fn new(url: &str, from: &str) -> Result<Self, InvalidMailSettings> {
        let from: Mailbox = from.parse().map_err(|_| InvalidMailSettings::From)?;
        let mut url = Url::parse(url).map_err(|_| InvalidMailSettings::Url)?;
        let has_user = !url.username().is_empty() || url.password().is_some();
        let bare = matches!(url.path(), "" | "/") && url.fragment().is_none();
        if !bare || url.host_str().is_none_or(str::is_empty) {
            return Err(InvalidMailSettings::Url);
        }
        match (url.scheme(), url.query()) {
            ("smtps", None) => {}
            ("smtp", None) => url.set_query(Some("tls=required")),
            ("smtp", Some("tls=none")) if has_user => {
                return Err(InvalidMailSettings::PasswordInTheClear);
            }
            ("smtp", Some("tls=none")) => url.set_query(None),
            _ => return Err(InvalidMailSettings::Url),
        }
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(url.as_str())
            .map_err(|_| InvalidMailSettings::Url)?
            .hello_name(ClientId::Domain(from.email.domain().to_owned()))
            .timeout(Some(TIMEOUT))
            .build();
        Ok(Self { transport, from })
    }
}

/// `Auto-Submitted: auto-generated` (RFC 3834): nobody's «out of office»
/// should answer.
#[derive(Clone)]
struct AutoSubmitted;

impl Header for AutoSubmitted {
    fn name() -> HeaderName {
        HeaderName::new_from_ascii_str("Auto-Submitted")
    }

    fn parse(_: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self)
    }

    fn display(&self) -> HeaderValue {
        HeaderValue::new(Self::name(), "auto-generated".to_owned())
    }
}

/// What went wrong, without what the server answered: it often repeats the
/// address, which must not reach the logs (E19-1).
fn failure(error: &SmtpError) -> MailError {
    let Some(code) = error.status() else {
        let why = if error.is_timeout() {
            "it took too long"
        } else if error.is_tls() {
            "the encrypted connection failed"
        } else if error.is_client() {
            "it does not offer what is needed, such as STARTTLS"
        } else {
            "the connection failed"
        };
        return MailError::Unavailable(why.to_owned());
    };
    let why = format!("it answered {code}");
    // From 530 to 538 it is about the user and the password of the
    // installation, never about one email: once mended, it goes.
    let about_the_user = (530..=538).contains(&u16::from(code));
    if error.is_permanent() && !about_the_user {
        MailError::Refused(why)
    } else {
        MailError::Unavailable(why)
    }
}

impl Mailer for SmtpMailer {
    async fn send(&self, message: &Message) -> Result<(), MailError> {
        let to: Address = message
            .to
            .parse()
            .map_err(|_| MailError::Refused("the address is not valid".to_owned()))?;
        let id = UuidV7Generator::new(SystemClock).generate();
        let email = lettre::Message::builder()
            .from(self.from.clone())
            .to(Mailbox::new(None, to))
            .subject(message.subject.as_str())
            .message_id(Some(format!("<{id}@{}>", self.from.email.domain())))
            .header(AutoSubmitted)
            .header(ContentType::TEXT_PLAIN)
            .body(message.body.clone())
            .map_err(|_| MailError::Refused("it could not be written".to_owned()))?;
        match self.transport.send(email).await {
            Ok(_) => Ok(()),
            Err(error) => Err(failure(&error)),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const FROM: &str = "Ceiba <ceiba@example.com>";

    #[test]
    fn takes_an_encrypted_server_or_one_without_a_password() {
        for url in [
            "smtps://user:p%40ss@mail.example.com",
            "smtp://user%40example.com:pass@mail.example.com:587",
            "smtp://mail.example.com/",
            "smtp://localhost:2525?tls=none",
        ] {
            let mailer = SmtpMailer::new(url, FROM).unwrap();
            assert_eq!(format!("{mailer:?}"), "SmtpMailer(<hidden>)");
        }
    }

    #[test]
    fn refuses_what_is_not_a_mail_server_or_would_show_the_password() {
        let refused = |url| SmtpMailer::new(url, FROM).unwrap_err();
        assert_eq!(
            refused("smtp://user:pass@mail.example.com?tls=none"),
            InvalidMailSettings::PasswordInTheClear
        );
        for url in [
            "mail.example.com",
            "https://mail.example.com",
            "smtp://",
            "smtp://mail.example.com/inbox",
            "smtp://mail.example.com?tls=opportunistic",
            "smtps://mail.example.com?tls=none",
            "smtps://user:a#b@mail.example.com",
        ] {
            assert_eq!(refused(url), InvalidMailSettings::Url, "{url}");
        }
        for from in ["", "Ceiba", "ceiba@", "a@b.com\r\nBcc: c@d.com"] {
            let error = SmtpMailer::new("smtps://mail.example.com", from).unwrap_err();
            assert_eq!(error, InvalidMailSettings::From, "{from:?}");
        }
    }
}
