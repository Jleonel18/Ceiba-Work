//! Micro-kernel of Ceiba Work.
//!
//! Hosts what every module shares: the event inbox and its delivery, and
//! shared types (identifiers, clock, language, budgets, health). The plugin
//! registry and the extension points of the design (`docs/architecture.md`)
//! will live here too, and do not exist yet.
//! It knows nothing about business concepts such as issues or sprints.
//!
//! Each piece is added by the first user story that needs it.

mod budget;
mod clock;
mod events;
mod health;
mod id;
mod language;
mod text;

pub use budget::{BudgetAnswer, BudgetError, WriteBudget, answer as budget_answer, window_is_over};
pub use clock::{Clock, InvalidTimestamp, SystemClock, Timestamp};
pub use events::{
    DEFAULT_DELIVERY_BATCH, DeliverPendingEvents, DeliveryError, DeliveryReport, EventHandler,
    EventInbox, HandlerError, PendingEvent, RetryPolicy, Subscription,
};
pub use health::{StorageHealth, StorageUnavailable};
pub use id::{Id, IdGenerator, InvalidId, UuidV7Generator};
pub use language::{Language, UnknownLanguage};
pub use text::is_storable;

#[cfg(feature = "testing")]
pub mod testing;
