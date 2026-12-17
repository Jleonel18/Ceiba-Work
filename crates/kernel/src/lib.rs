//! Micro-kernel of Ceiba Work.
//!
//! Hosts what every module shares: the event bus, the plugin registry, the
//! extension points and shared types (identifiers, clock, actor, errors).
//! It knows nothing about business concepts such as issues or sprints.
//!
//! Each piece is added by the first user story that needs it.

mod budget;
mod clock;
mod events;
mod health;
mod id;
mod language;

pub use budget::{BudgetAnswer, BudgetError, WriteBudget, answer as budget_answer, window_is_over};
pub use clock::{Clock, InvalidTimestamp, SystemClock, Timestamp};
pub use events::{
    DEFAULT_DELIVERY_BATCH, DeliverPendingEvents, DeliveryError, DeliveryReport, EventHandler,
    EventInbox, HandlerError, PendingEvent, RetryPolicy, Subscription,
};
pub use health::{StorageHealth, StorageUnavailable};
pub use id::{Id, IdGenerator, InvalidId, UuidV7Generator};
pub use language::{Language, UnknownLanguage};

#[cfg(feature = "testing")]
pub mod testing;
