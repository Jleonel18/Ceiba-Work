-- The single log of domain events (decision D12). Append-only: rows are
-- never updated or deleted. Columns about projects and issues are added by
-- the stories that first need them.
CREATE TABLE change_event (
    id          uuid        NOT NULL PRIMARY KEY,
    kind        text        NOT NULL,
    -- What happened, as JSON; its shape depends on the kind.
    payload     jsonb       NOT NULL,
    occurred_at timestamptz NOT NULL,
    created_at  timestamptz NOT NULL,
    updated_at  timestamptz NOT NULL
);

CREATE INDEX change_event_occurred_at ON change_event (occurred_at);
