-- The provider of artificial intelligence each organization is connected
-- with, one at most (E14-2, D76).
CREATE TABLE ai_connection (
    organization_id uuid        NOT NULL PRIMARY KEY REFERENCES organization (id),
    -- Sealed with the key of the installation, which is not here.
    api_key         text        NOT NULL,
    model           text        NOT NULL CHECK (model IN ('best', 'balanced', 'fast')),
    connected_by    uuid        NOT NULL REFERENCES account (id),
    connected_at    timestamptz NOT NULL
);
