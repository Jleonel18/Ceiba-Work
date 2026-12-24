-- no-transaction
-- Projects from the Kanban and bug tracking templates (E2-7, D83).
--
-- SQLite cannot change a CHECK, so the table is rebuilt with the same
-- columns, in the same order, and the same index. Other tables refer to
-- `project`, one of them deleting its rows with it, so this follows the
-- procedure of `0032_local_account`: references off, the rebuild in a
-- transaction of its own, references on. If the process stops before sqlx
-- records the migration, running it again gives the same result.
PRAGMA foreign_keys = OFF;
BEGIN IMMEDIATE;
CREATE TABLE project_d83 (
    id               TEXT    NOT NULL PRIMARY KEY,
    organization_id  TEXT    NOT NULL REFERENCES organization (id),
    -- 2 to 10 capital letters and digits, starting with a letter.
    key              TEXT    NOT NULL CHECK (length(key) BETWEEN 2 AND 10),
    name             TEXT    NOT NULL,
    template         TEXT    NOT NULL CHECK (template IN ('scrum', 'kanban', 'bugs')),
    revision         INTEGER NOT NULL CHECK (revision >= 1),
    created_at       TEXT    NOT NULL,
    updated_at       TEXT    NOT NULL,
    members_revision INTEGER NOT NULL DEFAULT 1 CHECK (members_revision >= 1),
    code             TEXT    NOT NULL DEFAULT '',
    description      TEXT,
    UNIQUE (organization_id, key)
) STRICT;
INSERT INTO project_d83 (id, organization_id, key, name, template, revision, created_at,
                         updated_at, members_revision, code, description)
SELECT id, organization_id, key, name, template, revision, created_at,
       updated_at, members_revision, code, description
FROM project;
DROP TABLE project;
ALTER TABLE project_d83 RENAME TO project;
CREATE UNIQUE INDEX project_code ON project (code);
COMMIT;
PRAGMA foreign_keys = ON;
