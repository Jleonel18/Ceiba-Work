-- The single log of domain events (decision D12). Append-only: rows are
-- never updated or deleted. Columns about projects and issues are added by
-- the stories that first need them.
CREATE TABLE change_event (
    id          TEXT NOT NULL PRIMARY KEY,
    kind        TEXT NOT NULL,
    -- What happened, as JSON; its shape depends on the kind.
    payload     TEXT NOT NULL CHECK (json_valid(payload)),
    occurred_at TEXT NOT NULL,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
) STRICT;

CREATE INDEX change_event_occurred_at ON change_event (occurred_at);
