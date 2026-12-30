//! The limited attempts to give one's own password with a session open
//! (E1-11, D28): to change it (E1-4) and to deactivate the account (E1-10).

use ceiba_kernel::Timestamp;

use super::log_in::applicable;
use super::ports::{KnownDeviceRepository, LoginAttemptRepository, SessionTokens, StorageError};
use crate::domain::{Account, AttemptDecision, KnownDevice, LoginThrottlePolicy};

/// The decision about one attempt, made before its password is checked.
pub(super) enum CountedAttempt {
    /// It may be checked. With the known device it was counted under, if its
    /// mark counts for the account; otherwise it was counted under the
    /// username (D28).
    Allowed(Option<KnownDevice>),
    /// None is checked until then, not even the right one.
    Locked { until: Timestamp },
}

/// Counts an attempt to give the password of `account`, or refuses it while
/// it has to wait, with the same rule and the same counts as logging in.
pub(super) async fn count_attempt<L, K, T>(
    attempts: &L,
    devices: &K,
    tokens: &T,
    account: &Account,
    mark: Option<&str>,
    now: Timestamp,
    throttle: LoginThrottlePolicy,
) -> Result<CountedAttempt, StorageError>
where
    L: LoginAttemptRepository,
    K: KnownDeviceRepository,
    T: SessionTokens,
{
    let mut device = match mark {
        Some(mark) => applicable(
            devices.find_by_token_hash(&tokens.hash(mark)).await?,
            Some(account.id()),
            now,
        ),
        None => None,
    };
    let mut decision = None;
    if let Some(known) = &device {
        decision = devices.register_attempt(known.id(), now, throttle).await?;
    }
    let decision = match decision {
        Some(decision) => decision,
        None => {
            // No device, or it was forgotten meanwhile.
            device = None;
            attempts
                .register_attempt(account.username(), now, throttle)
                .await?
        }
    };
    Ok(match decision {
        AttemptDecision::Allowed => CountedAttempt::Allowed(device),
        AttemptDecision::Locked { until } => CountedAttempt::Locked { until },
    })
}

/// The right password starts again the count it was made under, and only
/// that one, as in a login.
pub(super) async fn start_count_again<L, K>(
    attempts: &L,
    devices: &K,
    account: &Account,
    device: Option<&KnownDevice>,
    now: Timestamp,
) -> Result<(), StorageError>
where
    L: LoginAttemptRepository,
    K: KnownDeviceRepository,
{
    match device {
        Some(device) => {
            // Best effort: a count left behind only makes the person's own
            // wrong passwords wait a little more.
            let _ = devices.mark_used(device.id(), now).await;
            Ok(())
        }
        None => attempts.clear(account.username()).await,
    }
}
