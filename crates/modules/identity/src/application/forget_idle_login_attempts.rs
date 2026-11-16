use ceiba_kernel::Clock;

use super::ports::{LoginAttemptRepository, StorageError};
use crate::domain::LoginThrottlePolicy;

/// Use case: the server's housekeeping deletes the login attempts that no
/// longer matter (E1-11), so their storage does not grow with every username
/// anybody ever typed. Run it now and then; a record it misses only waits for
/// the next run, since an old record is forgotten anyway.
pub struct ForgetIdleLoginAttempts<'a, L, C> {
    attempts: &'a L,
    clock: &'a C,
    policy: LoginThrottlePolicy,
}

impl<'a, L, C> ForgetIdleLoginAttempts<'a, L, C>
where
    L: LoginAttemptRepository,
    C: Clock,
{
    /// `policy` must be the one `LogIn` uses: it says when a record is old.
    pub fn new(attempts: &'a L, clock: &'a C, policy: LoginThrottlePolicy) -> Self {
        Self {
            attempts,
            clock,
            policy,
        }
    }

    pub async fn execute(&self) -> Result<(), StorageError> {
        self.attempts
            .forget_idle(self.clock.now(), self.policy)
            .await
    }
}
