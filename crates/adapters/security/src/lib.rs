//! Security adapters: implement the ports that need cryptography or the
//! random source of the system.

mod password;
mod team_code;

pub use password::Argon2idPasswordHasher;
pub use team_code::RandomTeamCodeGenerator;
