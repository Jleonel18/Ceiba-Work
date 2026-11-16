use ceiba_kernel::Clock;

use super::ports::{KnownDeviceRepository, StorageError};

/// Use case: the server's housekeeping deletes the known devices nobody used
/// for longer than `KnownDevice::UNUSED_LIFETIME` (E1-11). They already stopped
/// counting at that moment; this only frees their storage, so it emits no
/// event. Run it now and then, next to [`super::ForgetIdleLoginAttempts`].
pub struct ForgetUnusedKnownDevices<'a, K, C> {
    devices: &'a K,
    clock: &'a C,
}

impl<'a, K, C> ForgetUnusedKnownDevices<'a, K, C>
where
    K: KnownDeviceRepository,
    C: Clock,
{
    pub fn new(devices: &'a K, clock: &'a C) -> Self {
        Self { devices, clock }
    }

    pub async fn execute(&self) -> Result<(), StorageError> {
        self.devices.forget_unused(self.clock.now()).await
    }
}
