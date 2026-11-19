-- The workflow of each project and its statuses (E5-1, D37). They belong to
-- the workflow module, which refers to projects, organizations and accounts
-- only by their identifiers: no foreign keys to the tables of other
-- modules, as with organization_standing (D25).
--
-- Instants are text in UTC: 2026-11-10T15:00:00.000Z. revision grows by one
-- with every change (optimistic locking). Until E5-5 the board has one
-- column per status, so it has no table of its own.
CREATE TABLE workflow (
    project_id      TEXT    NOT NULL PRIMARY KEY,
    organization_id TEXT    NOT NULL,
    -- One of the statuses of the done group.
    default_done    TEXT    NOT NULL,
    board_mode      TEXT    NOT NULL CHECK (board_mode IN ('sprint')),
    revision        INTEGER NOT NULL CHECK (revision >= 1),
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL
) STRICT;

-- position orders the statuses of a workflow from 0. Names are unique in a
-- workflow ignoring case; the domain checks it, and the revision of the
-- workflow keeps two changes at once from both being saved.
CREATE TABLE status (
    id         TEXT    NOT NULL PRIMARY KEY,
    project_id TEXT    NOT NULL REFERENCES workflow (project_id),
    name       TEXT    NOT NULL CHECK (length(name) >= 1),
    category   TEXT    NOT NULL CHECK (category IN ('to_do', 'in_progress', 'done')),
    position   INTEGER NOT NULL CHECK (position >= 0)
) STRICT;

CREATE INDEX status_project_id ON status (project_id);
