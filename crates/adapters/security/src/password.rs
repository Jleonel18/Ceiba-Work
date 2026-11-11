use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash as PhcString;
use argon2::password_hash::{Error, PasswordHasher as _, PasswordVerifier as _};
use ceiba_identity::application::ports::{PasswordHasher, SecurityError};
use ceiba_identity::domain::{Password, PasswordHash};

fn security_error(context: &str, error: impl std::fmt::Display) -> SecurityError {
    SecurityError {
        message: format!("{context}: {error}"),
    }
}

/// Hashes passwords with Argon2id, version 19, with the parameters OWASP
/// recommends: 19 MiB of memory, 2 passes, 1 lane. Each hash gets its own
/// random salt.
///
/// Hashes are stored in PHC format (`$argon2id$v=19$m=19456,t=2,p=1$...`),
/// which carries the algorithm and its parameters. Verification reads them
/// from the hash, so the parameters can be raised later without breaking the
/// passwords already stored.
///
/// Hashing takes tens of milliseconds of CPU on purpose. A server must run
/// it outside the threads that serve requests.
#[derive(Default)]
pub struct Argon2idPasswordHasher {
    // The default is Argon2id, version 19, with the recommended parameters.
    argon2: Argon2<'static>,
}

impl std::fmt::Debug for Argon2idPasswordHasher {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Argon2idPasswordHasher")
    }
}

impl PasswordHasher for Argon2idPasswordHasher {
    fn hash(&self, password: &Password) -> Result<PasswordHash, SecurityError> {
        // The salt comes from the random source of the system.
        let hash: PhcString = self
            .argon2
            .hash_password(password.expose().as_bytes())
            .map_err(|error| security_error("hashing the password failed", error))?;
        Ok(PasswordHash::new(hash.to_string()))
    }

    fn verify(&self, plaintext: &str, hash: &PasswordHash) -> Result<bool, SecurityError> {
        let stored = PhcString::new(hash.as_str())
            .map_err(|error| security_error("the stored password hash is not readable", error))?;
        // The library takes a hash without salt or output for a wrong
        // password; for us it is damaged data.
        if stored.salt.is_none() || stored.hash.is_none() {
            return Err(SecurityError {
                message: "the stored password hash is incomplete".to_owned(),
            });
        }
        // The comparison inside takes the same time whatever the password.
        match self.argon2.verify_password(plaintext.as_bytes(), &stored) {
            Ok(()) => Ok(true),
            Err(Error::PasswordInvalid) => Ok(false),
            Err(error) => Err(security_error(
                "the stored password hash cannot be checked",
                error,
            )),
        }
    }
}
