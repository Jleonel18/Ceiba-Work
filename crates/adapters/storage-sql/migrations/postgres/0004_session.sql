-- Sessions of the identity module (E1-3). The token is never stored, only
-- its hash. created_at is when the session started.
CREATE TABLE session (
    id         uuid        NOT NULL PRIMARY KEY,
    account_id uuid        NOT NULL REFERENCES account (id),
    token_hash text        NOT NULL UNIQUE,
    device     text,
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);

CREATE INDEX session_account_id ON session (account_id);
