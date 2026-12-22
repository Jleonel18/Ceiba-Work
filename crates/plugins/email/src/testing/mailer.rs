use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::application::ports::{MailError, Mailer};
use crate::domain::Message;

/// A mail server that only remembers what it was given.
#[derive(Debug, Default)]
pub struct FakeMailer {
    sent: Mutex<Vec<Message>>,
    /// What it answers until told otherwise.
    fails: Mutex<Option<MailError>>,
}

impl FakeMailer {
    pub fn sent(&self) -> MutexGuard<'_, Vec<Message>> {
        self.sent.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn fail_with(&self, error: Option<MailError>) {
        *self.fails.lock().unwrap_or_else(PoisonError::into_inner) = error;
    }
}

impl Mailer for FakeMailer {
    async fn send(&self, message: &Message) -> Result<(), MailError> {
        let fails = self.fails.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(error) = fails.clone() {
            return Err(error);
        }
        self.sent().push(message.clone());
        Ok(())
    }
}
