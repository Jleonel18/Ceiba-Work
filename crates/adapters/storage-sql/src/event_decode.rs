//! How a row of `change_event` becomes a domain event again, shared by both
//! engines: the inverse of [`event_row`](crate::event_row), used to deliver
//! stored events to their subscribers (D29).

use ceiba_identity::domain::{AccountId, IdentityEvent, OrganizationId, OrganizationName};
use ceiba_kernel::{DeliveryError, Id, PendingEvent, Timestamp};
use serde_json::Value;

use crate::error::delivery_error;

/// The values of one row of `change_event`, as read.
pub(crate) struct StoredEvent {
    pub id: String,
    pub kind: String,
    /// JSON text.
    pub payload: String,
    pub occurred_at: Timestamp,
}

/// Decodes a stored identity event. A kind with no decoder here or a
/// payload that does not have the expected shape is an error, never a
/// panic: the log is only read, and what it holds is not trusted.
pub(crate) fn decode_identity_event(
    stored: &StoredEvent,
) -> Result<PendingEvent<IdentityEvent>, DeliveryError> {
    let payload: Value = serde_json::from_str(&stored.payload)
        .map_err(|error| malformed(stored, format!("payload is not JSON: {error}")))?;
    let event_id = parse_id(&stored.id)
        .ok_or_else(|| malformed(stored, "identifier is not a UUID".to_owned()))?;
    let occurred_at = stored.occurred_at;
    let field = |name: &str| -> Result<Id, DeliveryError> {
        payload
            .get(name)
            .and_then(Value::as_str)
            .and_then(parse_id)
            .ok_or_else(|| malformed(stored, format!("field {name:?} is not an identifier")))
    };
    let organization = || field("organization_id").map(OrganizationId::new);
    let account = |name: &str| field(name).map(AccountId::new);

    let event = match stored.kind.as_str() {
        "OrganizationFounded" => {
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| malformed(stored, "field \"name\" is not text".to_owned()))?;
            IdentityEvent::OrganizationFounded {
                event_id,
                organization_id: organization()?,
                name: OrganizationName::new(name)
                    .map_err(|_| malformed(stored, "organization name is not valid".to_owned()))?,
                account_id: account("account_id")?,
                occurred_at,
            }
        }
        "MemberJoinedOrganization" => IdentityEvent::MemberJoinedOrganization {
            event_id,
            organization_id: organization()?,
            account_id: account("account_id")?,
            occurred_at,
        },
        "MemberExpelled" => IdentityEvent::MemberExpelled {
            event_id,
            organization_id: organization()?,
            account_id: account("account_id")?,
            expelled_by: account("expelled_by")?,
            occurred_at,
        },
        "MemberReadmitted" => IdentityEvent::MemberReadmitted {
            event_id,
            organization_id: organization()?,
            account_id: account("account_id")?,
            readmitted_by: account("readmitted_by")?,
            occurred_at,
        },
        other => {
            return Err(delivery_error(format!(
                "event {}: kind {other:?} cannot be delivered",
                stored.id
            )));
        }
    };
    Ok(PendingEvent {
        id: event_id,
        event,
        // The inbox that read the row knows the failures; it sets this.
        attempts: 0,
    })
}

fn parse_id(text: &str) -> Option<Id> {
    text.parse().ok()
}

fn malformed(stored: &StoredEvent, reason: String) -> DeliveryError {
    delivery_error(format!(
        "stored event {} ({}) is malformed: {reason}",
        stored.id, stored.kind
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::event_row::event_row;

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-16T15:00:00.123Z").unwrap()
    }

    fn new_id() -> Id {
        Id::new_v7(now())
    }

    fn round_trip(event: IdentityEvent) {
        let row = event_row(&event);
        let stored = StoredEvent {
            id: row.id,
            kind: row.kind.to_owned(),
            payload: row.payload,
            occurred_at: row.occurred_at,
        };
        let decoded = decode_identity_event(&stored).unwrap();
        assert_eq!(decoded.id, event.id());
        assert_eq!(decoded.event, event);
    }

    fn account() -> AccountId {
        AccountId::new(new_id())
    }

    #[test]
    fn an_organization_founded_event_survives_the_row() {
        round_trip(IdentityEvent::OrganizationFounded {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            name: OrganizationName::new("Ceiba").unwrap(),
            account_id: account(),
            occurred_at: now(),
        });
    }

    #[test]
    fn a_member_joined_event_survives_the_row() {
        round_trip(IdentityEvent::MemberJoinedOrganization {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            account_id: account(),
            occurred_at: now(),
        });
    }

    #[test]
    fn a_member_expelled_event_survives_the_row() {
        round_trip(IdentityEvent::MemberExpelled {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            account_id: account(),
            expelled_by: account(),
            occurred_at: now(),
        });
    }

    #[test]
    fn a_member_readmitted_event_survives_the_row() {
        round_trip(IdentityEvent::MemberReadmitted {
            event_id: new_id(),
            organization_id: OrganizationId::new(new_id()),
            account_id: account(),
            readmitted_by: account(),
            occurred_at: now(),
        });
    }

    fn stored(kind: &str, payload: &str) -> StoredEvent {
        StoredEvent {
            id: new_id().to_string(),
            kind: kind.to_owned(),
            payload: payload.to_owned(),
            occurred_at: now(),
        }
    }

    #[test]
    fn a_kind_with_no_decoder_is_an_error() {
        let error = decode_identity_event(&stored("AccountRegistered", "{}")).unwrap_err();
        assert!(error.message.contains("AccountRegistered"));
    }

    #[test]
    fn a_malformed_payload_is_an_error() {
        for payload in [
            "not json",
            "{}",
            r#"{"organization_id": 7, "account_id": "x"}"#,
            r#"{"organization_id": "nope", "account_id": "nope"}"#,
        ] {
            assert!(decode_identity_event(&stored("MemberJoinedOrganization", payload)).is_err());
        }
        // A well-formed payload with a missing field.
        let one = new_id().to_string();
        let payload = format!(r#"{{"organization_id": "{one}", "account_id": "{one}"}}"#);
        assert!(decode_identity_event(&stored("MemberExpelled", &payload)).is_err());
        // An invalid identifier of the event itself.
        let mut bad_id = stored("MemberJoinedOrganization", &payload);
        bad_id.id = "nope".to_owned();
        assert!(decode_identity_event(&bad_id).is_err());
    }
}
