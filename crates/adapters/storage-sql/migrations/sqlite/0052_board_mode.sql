-- no-transaction
-- The board of a project is worked by sprints or is continuous (E5-3, D100).
--
-- SQLite cannot change a CHECK, so the table is rebuilt with the same
-- columns, in the same order. `status` and `board_column` refer to it, so
-- this follows the procedure of `0045_project_template`: references off, the
-- rebuild in a transaction of its own, references on. If the process stops
-- before sqlx records the migration, running it again gives the same result.
PRAGMA foreign_keys = OFF;
BEGIN IMMEDIATE;
CREATE TABLE workflow_d100 (
    project_id      TEXT    NOT NULL PRIMARY KEY,
    organization_id TEXT    NOT NULL,
    -- One of the statuses of the done group.
    default_done    TEXT    NOT NULL,
    board_mode      TEXT    NOT NULL CHECK (board_mode IN ('sprint', 'kanban')),
    revision        INTEGER NOT NULL CHECK (revision >= 1),
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL
) STRICT;
INSERT INTO workflow_d100 (project_id, organization_id, default_done, board_mode, revision,
                           created_at, updated_at)
SELECT project_id, organization_id, default_done, board_mode, revision,
       created_at, updated_at
FROM workflow;
DROP TABLE workflow;
ALTER TABLE workflow_d100 RENAME TO workflow;
COMMIT;
PRAGMA foreign_keys = ON;
