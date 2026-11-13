-- Projects and their memberships (E2-1). A project belongs to an
-- organization, and its key is unique within it, not in the whole server
-- (D24): another organization may use the same key.
--
-- revision grows by one with every change (optimistic locking). The
-- workflow of the project (its statuses and board) is created from the
-- template by the workflow module, in its own tables.
CREATE TABLE project (
    id                uuid        NOT NULL PRIMARY KEY,
    organization_id   uuid        NOT NULL REFERENCES organization (id),
    -- 2 to 10 capital letters and digits, starting with a letter.
    key               text        NOT NULL CHECK (length(key) BETWEEN 2 AND 10),
    name              text        NOT NULL,
    template          text        NOT NULL CHECK (template IN ('scrum')),
    -- The number the next issue gets; numbers are never reused.
    next_issue_number bigint      NOT NULL CHECK (next_issue_number >= 1),
    revision          bigint      NOT NULL CHECK (revision >= 1),
    created_at        timestamptz NOT NULL,
    updated_at        timestamptz NOT NULL,
    UNIQUE (organization_id, key)
);

-- One per account and project. created_at is when the account joined it.
CREATE TABLE membership (
    project_id uuid        NOT NULL REFERENCES project (id),
    account_id uuid        NOT NULL REFERENCES account (id),
    role       text        NOT NULL CHECK (role IN ('admin', 'member', 'read_only')),
    revision   bigint      NOT NULL CHECK (revision >= 1),
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    PRIMARY KEY (project_id, account_id)
);

CREATE INDEX membership_account_id ON membership (account_id);
