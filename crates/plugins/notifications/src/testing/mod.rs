//! In-memory adapter and reusable port contract for tests.

mod in_memory;
pub mod notification_repository_contract;

pub use in_memory::InMemoryNotificationRepository;
