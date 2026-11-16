//! How domain values are written in, and read from, the API: identifiers as
//! UUID strings, instants as RFC 3339 in UTC, enumerations as stable
//! snake_case words.

use ceiba_identity::domain::{OrganizationId, OrganizationRole, SessionStatus};
use ceiba_kernel::{Id, Timestamp};

use crate::error::ApiError;

pub(crate) fn id(id: Id) -> String {
    id.to_string()
}

/// As the kernel writes it: `2026-11-16T15:00:00Z`.
pub(crate) fn instant(instant: Timestamp) -> String {
    instant.to_string()
}

pub(crate) fn role(role: OrganizationRole) -> &'static str {
    match role {
        OrganizationRole::Owner => "owner",
        OrganizationRole::Admin => "admin",
        OrganizationRole::Member => "member",
    }
}

pub(crate) fn session_status(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Active => "active",
        SessionStatus::Revoked => "revoked",
        SessionStatus::Expired => "expired",
    }
}

/// The whole seconds from `now` until `later`; none if it already passed.
pub(crate) fn seconds_until(now: Timestamp, later: Timestamp) -> u64 {
    let millis = later.as_unix_millis().saturating_sub(now.as_unix_millis());
    u64::try_from(millis / 1000).unwrap_or(0)
}

/// The organization of a path such as `/organizations/{org}/members`. Text
/// that is not a UUID is answered exactly like an organization that does
/// not exist, and that one like an organization of others: 403
/// `not_allowed` (D27), so nobody learns which organizations exist.
pub(crate) fn organization_id(text: &str) -> Result<OrganizationId, ApiError> {
    text.parse::<Id>()
        .map(OrganizationId::new)
        .map_err(|_| ApiError::not_allowed())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn counts_whole_seconds_and_never_below_zero() {
        let now = Timestamp::parse_rfc3339("2026-11-16T15:00:00Z").unwrap();
        let later = Timestamp::parse_rfc3339("2026-12-16T15:00:00.999Z").unwrap();
        assert_eq!(seconds_until(now, later), 30 * 24 * 60 * 60);
        assert_eq!(seconds_until(later, now), 0);
    }

    #[test]
    fn an_organization_that_is_not_a_uuid_is_not_allowed() {
        let error = organization_id("not-a-uuid").unwrap_err();
        assert_eq!(
            format!("{error:?}"),
            format!("{:?}", ApiError::not_allowed())
        );
        assert!(organization_id("0196f9a2-7c1e-7d3a-9b2f-4c5d6e7f8a9b").is_ok());
    }
}
