//! Shared composition root for the server and desktop applications.
//!
//! The ports and event delivery are generic over the storage engine, so the
//! server and local desktop use the same wiring without linking each other's
//! database drivers.

mod backup;
mod delivery;
mod email;
mod engine;
mod github;
mod hasher;
pub mod logging;
mod outside;
mod ports;
mod web;

#[cfg(feature = "sqlite")]
pub mod local;

#[cfg(feature = "sqlite")]
pub use local::local_router;

pub use backup::{
    BackupWriter, DEFAULT_BACKUP_KEEP, backup_name, prepare_backup_dir, replace_backup,
    spawn_daily_backups, take_backup,
};
pub use delivery::{
    DELIVERY_BACKOFF, DELIVERY_INTERVAL, DeliveryLanes, ReportingHandler, StoredEvent,
    spawn_event_delivery,
};
pub use email::spawn_email;
pub use engine::Engine;
pub use github::{DEFAULT_GITHUB_SYNC, GitHubSettings, spawn_github_sync, vault_with_key_file};
pub use hasher::YieldingPasswordHasher;
pub use logging::{
    InvalidLogFilter, InvalidLogFormat, LOG_FORMAT_VARIABLE, LOG_VARIABLE, LogFilter, LogFormat,
    install_logs, log_subscriber,
};
#[cfg(feature = "built-in")]
pub use outside::BuiltIn;
pub use outside::{Outside, spawn_keep_programs};
pub use ports::{DeliveryWakeUps, DeliveryWaker, Ports};
pub use web::{WebInterface, serve_interface};
