-- Undoes 0034_project_keys (E2-3, E2-4, D68). The old keys of the projects
-- stop working and are free again, and their descriptions are lost.
-- Deleted projects stay deleted: only the record of them goes.
DROP TABLE deleted_project;
DROP TABLE project_key;
ALTER TABLE project DROP COLUMN description;
