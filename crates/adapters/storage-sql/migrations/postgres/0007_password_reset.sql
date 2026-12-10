-- One-time codes to reset a password (E1-6). The code is never stored, only
-- its hash. created_at is when the code was issued; used_at, when it was
-- spent, after which the row never changes.
CREATE TABLE password_reset (
    id                 uuid        NOT NULL PRIMARY KEY,
    account_id         uuid        NOT NULL REFERENCES account (id),
    token_hash         text        NOT NULL UNIQUE,
    issued_by          uuid        NOT NULL REFERENCES account (id),
    credential_version bigint      NOT NULL,
    expires_at         timestamptz NOT NULL,
    used_at            timestamptz,
    created_at         timestamptz NOT NULL,
    updated_at         timestamptz NOT NULL
);
