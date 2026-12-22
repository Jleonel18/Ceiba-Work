//! Security adapters: implement the ports that need cryptography or the
//! random source of the system.

mod password;
mod project_code;
mod session_token;
mod team_code;
mod vault;

pub use password::Argon2idPasswordHasher;
pub use project_code::RandomProjectCodeGenerator;
pub use session_token::RandomSessionTokens;
pub use team_code::RandomTeamCodeGenerator;
pub use vault::{MIN_SECRET_KEY_LENGTH, SecretVault, WeakSecretKey, new_secret_key};
