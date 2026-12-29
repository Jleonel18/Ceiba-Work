-- Undoes 0052_board_mode (E5-3, D100): every project is left by sprints, the
-- only mode the release before knows. Which ones were continuous is lost.
-- The undo runs with the references off and checks them all before
-- committing (`SqliteStorage::undo_migration`).
CREATE TABLE workflow_before_d100 (
    project_id      TEXT    NOT NULL PRIMARY KEY,
    organization_id TEXT    NOT NULL,
    -- One of the statuses of the done group.
    default_done    TEXT    NOT NULL,
    board_mode      TEXT    NOT NULL CHECK (board_mode IN ('sprint')),
    revision        INTEGER NOT NULL CHECK (revision >= 1),
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL
) STRICT;
INSERT INTO workflow_before_d100 (project_id, organization_id, default_done, board_mode, revision,
                                  created_at, updated_at)
SELECT project_id, organization_id, default_done, 'sprint', revision,
       created_at, updated_at
FROM workflow;
DROP TABLE workflow;
ALTER TABLE workflow_before_d100 RENAME TO workflow;
