-- The versions of each project (E7-1, D84). `name_key` is the name in
-- lowercase, as the domain writes it: neither engine lowers every letter the
-- same way, and the name is unique whatever its case.
CREATE TABLE version (
    id              uuid        NOT NULL PRIMARY KEY,
    organization_id uuid        NOT NULL,
    project_id      uuid        NOT NULL,
    name            text        NOT NULL,
    name_key        text        NOT NULL,
    description     text,
    release_date    date,
    state           text        NOT NULL CHECK (state IN ('unreleased', 'released')),
    revision        bigint      NOT NULL,
    released_at     timestamptz,
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL,
    CHECK ((state = 'released') = (released_at IS NOT NULL))
);

CREATE UNIQUE INDEX version_name_per_project ON version (project_id, name_key);

-- The version of an issue; empty is none. Only an identifier of the planning
-- module, without a foreign key between modules, as `sprint_id`.
ALTER TABLE issue ADD COLUMN version_id uuid;

CREATE INDEX issue_version ON issue (project_id, version_id);

-- The versions the issues module recorded as released, as
-- `issue_closed_sprint` with the closed sprints: the reaction
-- `issues.version-released` inserts the row in the same transaction that
-- moves the open issues, and no issue goes to a version recorded here.
CREATE TABLE issue_released_version (
    version_id  uuid        NOT NULL PRIMARY KEY,
    project_id  uuid        NOT NULL,
    released_at timestamptz NOT NULL
);

-- The entries of the history that undoing this migration put aside.
UPDATE change_event SET kind = 'IssueFieldChanged'
WHERE kind = 'IssueVersionChanged';
