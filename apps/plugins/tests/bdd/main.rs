//! Acceptance tests (BDD): the application talks to the real programs of the
//! plugins (E11-5). They are signed with a key made here, published in a
//! folder, downloaded and asked, against a server that answers as GitHub or
//! a provider would.
//!
//! The programs that misbehave are `sh` scripts: only on Unix.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
mod scenarios;
#[cfg(unix)]
mod server;

#[cfg(unix)]
fn main() {
    scenarios::run();
}

#[cfg(not(unix))]
fn main() {}
