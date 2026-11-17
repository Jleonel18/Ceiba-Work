-- Durable delivery of events to their subscribers (decision D29): which
-- subscriber has handled which event of `change_event`. The log stays
-- append-only; what a subscriber has not acknowledged is pending for it,
-- including the events stored before the subscriber existed.
CREATE TABLE event_delivery (
    -- The stable name of the subscriber, such as `projects.organization-standing`.
    subscriber   TEXT NOT NULL,
    event_id     TEXT NOT NULL REFERENCES change_event (id),
    delivered_at TEXT NOT NULL,
    PRIMARY KEY (subscriber, event_id)
) STRICT;

-- Looking for the pending events asks for some kinds, oldest first.
CREATE INDEX change_event_kind_occurred_at ON change_event (kind, occurred_at);
