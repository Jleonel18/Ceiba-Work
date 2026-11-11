use std::fmt::Display;

use ceiba_identity::application::ports::StorageError;

/// Turns a failure of the database, or of data read from it, into the error
/// of the ports.
pub(crate) fn storage_error(error: impl Display) -> StorageError {
    StorageError {
        message: error.to_string(),
    }
}
