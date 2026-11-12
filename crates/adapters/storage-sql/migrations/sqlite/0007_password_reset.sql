-- One-time codes to reset a password (E1-6). The code is never stored, only
-- its hash. created_at is when the code was issued; used_at, when it was
-- spent, after which the row never changes.
CREATE TABLE password_reset (
    id                 TEXT    NOT NULL PRIMARY KEY,
    account_id         TEXT    NOT NULL REFERENCES account (id),
    token_hash         TEXT    NOT NULL UNIQUE,
    issued_by          TEXT    NOT NULL REFERENCES account (id),
    credential_version INTEGER NOT NULL,
    expires_at         TEXT    NOT NULL,
    used_at            TEXT,
    created_at         TEXT    NOT NULL,
    updated_at         TEXT    NOT NULL
) STRICT;
