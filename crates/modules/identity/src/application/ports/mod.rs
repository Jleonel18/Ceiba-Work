//! Output ports of the identity module: traits the use cases depend on
//! (repositories, password hasher, event publisher...).
//!
//! Adapters implement them: in-memory ones for tests, SQL ones for
//! production.
