//! Shared composition root for the server and desktop applications.
//!
//! The ports and event delivery are generic over the storage engine, so the
//! server and local desktop use the same wiring without linking each other's
//! database drivers.

mod delivery;
mod engine;
mod hasher;
mod ports;
mod web;

#[cfg(feature = "sqlite")]
pub mod local;

#[cfg(feature = "sqlite")]
pub use local::local_router;

pub use delivery::{DELIVERY_INTERVAL, ReportingHandler, spawn_event_delivery};
pub use engine::Engine;
pub use hasher::YieldingPasswordHasher;
pub use ports::{DeliveryWaker, Ports};
pub use web::{WebInterface, serve_interface};
