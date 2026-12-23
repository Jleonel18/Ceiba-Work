use std::time::Duration;

use ceiba_kernel::Clock;

use super::ports::{Core, MailError, Mailer, PreferenceRepository, StorageError, Unread};
use crate::domain::{Message, compose};

/// What is older than this is no longer news: it stays in the bell and is
/// not sent. It is what bounds the retries of a mail server that is down.
pub const TOO_OLD: Duration = Duration::from_secs(24 * 60 * 60);

/// What became of the next person with something unread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// There is nobody.
    Nothing,
    Sent,
    /// There was nothing to send to them.
    Skipped,
    /// The mail server does not want it: it is not tried again.
    Refused(String),
    /// The mail server did not work: it is tried again later.
    Unavailable(String),
}

/// Use case: sends the next person what they did not read in the bell in
/// time, in one email (E15-2). Nobody asks for it: it runs by itself.
///
/// If the server stops between sending and settling, that email is sent
/// again: better twice than never.
pub struct SendDue<'a, R, C, M, K> {
    pub preferences: &'a R,
    pub core: &'a C,
    pub mailer: &'a M,
    pub clock: &'a K,
    /// Where people open Ceiba, without a final slash.
    pub public_url: &'a str,
}

impl<R: PreferenceRepository, C: Core, M: Mailer, K: Clock> SendDue<'_, R, C, M, K> {
    pub async fn execute(&self) -> Result<Outcome, StorageError> {
        let Some(mut unread) = self.core.take_unread().await? else {
            return Ok(Outcome::Nothing);
        };
        let taken = std::mem::take(&mut unread.taken);
        let outcome = match self.message(unread).await? {
            None => Outcome::Skipped,
            Some(message) => match self.mailer.send(&message).await {
                Ok(()) => Outcome::Sent,
                Err(MailError::Refused(why)) => Outcome::Refused(why),
                Err(MailError::Unavailable(why)) => return Ok(Outcome::Unavailable(why)),
            },
        };
        self.core.settle(&taken).await?;
        Ok(outcome)
    }

    /// The email for them, if they are to get one.
    async fn message(&self, unread: Unread) -> Result<Option<Message>, StorageError> {
        let Unread {
            recipient,
            organization,
            mut news,
            ..
        } = unread;
        let now = self.clock.now();
        news.retain(|one| one.occurred_at.saturating_add(TOO_OLD) > now);
        if news.is_empty()
            || !self.core.is_chosen(organization).await?
            || !self.core.belongs(recipient, organization).await?
        {
            return Ok(None);
        }
        let preference = self.preferences.find(recipient, organization).await?;
        let preference = preference.unwrap_or_default();
        if !preference.wanted {
            return Ok(None);
        }
        let Some(address) = self.core.address(recipient).await? else {
            return Ok(None);
        };
        let Some(name) = self.core.organization_name(organization).await? else {
            return Ok(None);
        };
        let language = preference.language;
        Ok(compose(&address, &name, &news, language, self.public_url))
    }
}
