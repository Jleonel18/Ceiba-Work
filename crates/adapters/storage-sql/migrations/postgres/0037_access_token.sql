-- Personal tokens (E1-12, D73): each lets an application act as its person
-- in one organization. The token is never stored, only its hash.
CREATE TABLE access_token (
    id                 uuid        NOT NULL PRIMARY KEY,
    account_id         uuid        NOT NULL REFERENCES account (id),
    organization_id    uuid        NOT NULL REFERENCES organization (id),
    name               text        NOT NULL,
    access             text        NOT NULL,
    token_hash         text        NOT NULL UNIQUE,
    credential_version bigint      NOT NULL,
    created_at         timestamptz NOT NULL,
    expires_at         timestamptz NOT NULL,
    revoked_at         timestamptz
);

CREATE INDEX access_token_account ON access_token (account_id, organization_id);
