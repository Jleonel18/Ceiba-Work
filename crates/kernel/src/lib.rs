//! Micro-kernel of Ceiba Work.
//!
//! Hosts what every module shares: the event bus, the plugin registry, the
//! extension points and shared types (identifiers, clock, actor, errors).
//! It knows nothing about business concepts such as issues or sprints.
//!
//! Intentionally empty for now: each piece is added by the first user story
//! that needs it.
