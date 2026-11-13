-- Projects and their memberships (E2-1). A project belongs to an
-- organization, and its key is unique within it, not in the whole server
-- (D24): another organization may use the same key.
--
-- Instants are text in UTC: 2026-11-10T15:00:00.000Z. revision grows by one
-- with every change (optimistic locking). The workflow of the project (its
-- statuses and board) is created from the template by the workflow module,
-- in its own tables.
CREATE TABLE project (
    id                TEXT    NOT NULL PRIMARY KEY,
    organization_id   TEXT    NOT NULL REFERENCES organization (id),
    -- 2 to 10 capital letters and digits, starting with a letter.
    key               TEXT    NOT NULL CHECK (length(key) BETWEEN 2 AND 10),
    name              TEXT    NOT NULL,
    template          TEXT    NOT NULL CHECK (template IN ('scrum')),
    -- The number the next issue gets; numbers are never reused.
    next_issue_number INTEGER NOT NULL CHECK (next_issue_number >= 1),
    revision          INTEGER NOT NULL CHECK (revision >= 1),
    created_at        TEXT    NOT NULL,
    updated_at        TEXT    NOT NULL,
    UNIQUE (organization_id, key)
) STRICT;

-- One per account and project. created_at is when the account joined it.
CREATE TABLE membership (
    project_id TEXT    NOT NULL REFERENCES project (id),
    account_id TEXT    NOT NULL REFERENCES account (id),
    role       TEXT    NOT NULL CHECK (role IN ('admin', 'member', 'read_only')),
    revision   INTEGER NOT NULL CHECK (revision >= 1),
    created_at TEXT    NOT NULL,
    updated_at TEXT    NOT NULL,
    PRIMARY KEY (project_id, account_id)
) STRICT;

CREATE INDEX membership_account_id ON membership (account_id);
