//! The email plugin at work (E15-2, D75): the task that sends what nobody
//! read in the bell in time.

use std::time::Duration;

use ceiba_email::application::ports::Mailer;
use ceiba_email::application::{Outcome, SendDue};
use ceiba_kernel::SystemClock;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use crate::engine::Engine;
use crate::ports::{DeliveryWaker, email_core, notifications_core};

/// How often the task looks for what is due.
const LOOK_EVERY: Duration = Duration::from_secs(15);

/// Sends each person what they did not read in time, one at a time. What
/// fails goes to the logs, never with an address, and what was not the fault
/// of the email is tried again later.
///
/// `public_url` is where people open Ceiba, without a final slash. `waker`
/// is only for the modules it asks, which it never makes publish.
pub fn spawn_email<E: Engine, M: Mailer + Send + Sync + 'static>(
    storage: &E,
    waker: DeliveryWaker,
    mailer: M,
    public_url: String,
) -> JoinHandle<()> {
    let preferences = storage.email_preferences();
    let core = email_core(storage, notifications_core(storage, waker));
    tokio::spawn(async move {
        let due = SendDue {
            preferences: &preferences,
            core: &core,
            mailer: &mailer,
            clock: &SystemClock,
            public_url: &public_url,
        };
        let mut look = tokio::time::interval(LOOK_EVERY);
        // After a pause (a suspended machine), one look is enough.
        look.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            look.tick().await;
            loop {
                match due.execute().await {
                    Ok(Outcome::Sent | Outcome::Skipped) => {}
                    Ok(Outcome::Nothing) => break,
                    Ok(Outcome::Refused(why)) => {
                        tracing::warn!(
                            error.message = %why,
                            "the mail server refused an email, which will not be sent"
                        );
                    }
                    Ok(Outcome::Unavailable(why)) => {
                        tracing::warn!(
                            error.message = %why,
                            "the mail server did not take an email, which will be tried again"
                        );
                        break;
                    }
                    Err(error) => {
                        tracing::error!(
                            error.message = %error.message,
                            "looking for what to send by email failed"
                        );
                        break;
                    }
                }
            }
        }
    })
}
