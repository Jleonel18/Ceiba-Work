-- Sessions of the identity module (E1-3). The token is never stored, only
-- its hash. created_at is when the session started.
CREATE TABLE session (
    id         TEXT NOT NULL PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES account (id),
    token_hash TEXT NOT NULL UNIQUE,
    device     TEXT,
    expires_at TEXT NOT NULL,
    revoked_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

CREATE INDEX session_account_id ON session (account_id);
