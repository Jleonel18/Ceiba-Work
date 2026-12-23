-- The provider of artificial intelligence each organization is connected
-- with, one at most (E14-2, D76).
CREATE TABLE ai_connection (
    organization_id TEXT NOT NULL PRIMARY KEY REFERENCES organization (id),
    -- Sealed with the key of the installation, which is not here.
    api_key         TEXT NOT NULL,
    model           TEXT NOT NULL CHECK (model IN ('best', 'balanced', 'fast')),
    connected_by    TEXT NOT NULL REFERENCES account (id),
    connected_at    TEXT NOT NULL
) STRICT;
