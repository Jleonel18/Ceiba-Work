-- Personal tokens (E1-12, D73): each lets an application act as its person
-- in one organization. The token is never stored, only its hash.
CREATE TABLE access_token (
    id                 TEXT NOT NULL PRIMARY KEY,
    account_id         TEXT NOT NULL REFERENCES account (id),
    organization_id    TEXT NOT NULL REFERENCES organization (id),
    name               TEXT NOT NULL,
    access             TEXT NOT NULL,
    token_hash         TEXT NOT NULL UNIQUE,
    credential_version INTEGER NOT NULL,
    created_at         TEXT NOT NULL,
    expires_at         TEXT NOT NULL,
    revoked_at         TEXT
) STRICT;

CREATE INDEX access_token_account ON access_token (account_id, organization_id);
