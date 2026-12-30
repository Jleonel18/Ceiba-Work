-- The ownership of an organization, offered to another member who has not
-- answered yet (E18-5, D102). One per organization at most. It is deleted
-- when it is accepted, rejected or cancelled; one that expired, or whose
-- member was expelled or changed the password, stays until another takes its
-- place.
CREATE TABLE ownership_transfer (
    organization_id       TEXT    NOT NULL PRIMARY KEY REFERENCES organization (id),
    id                    TEXT    NOT NULL UNIQUE,
    offered_by            TEXT    NOT NULL REFERENCES account (id),
    recipient             TEXT    NOT NULL REFERENCES account (id),
    -- admission_revision of the recipient when it was offered.
    recipient_admission   INTEGER NOT NULL CHECK (recipient_admission >= 1),
    -- credential_version of the account of the recipient when it was offered.
    recipient_credentials INTEGER NOT NULL CHECK (recipient_credentials >= 1),
    offered_at            TEXT    NOT NULL,
    expires_at            TEXT    NOT NULL,
    CHECK (offered_by <> recipient)
) STRICT;
