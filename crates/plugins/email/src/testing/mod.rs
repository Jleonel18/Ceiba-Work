//! In-memory adapters and reusable port contract for tests.

mod in_memory;
mod mailer;
pub mod preference_repository_contract;

pub use in_memory::InMemoryPreferenceRepository;
pub use mailer::FakeMailer;
