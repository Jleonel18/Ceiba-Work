-- Undoes 0047_project_rules (E2-6, D86). The rules are lost. The release
-- before admits one active sprint in each project: the oldest one stays, and
-- the others go back to planned, with their issues.
UPDATE sprint SET state = 'planned', revision = revision + 1
WHERE state = 'active' AND EXISTS (
    SELECT 1 FROM sprint AS older
    WHERE older.project_id = sprint.project_id AND older.state = 'active'
      AND (older.created_at, older.id) < (sprint.created_at, sprint.id)
);
DROP INDEX sprint_active;
CREATE UNIQUE INDEX sprint_one_active_per_project ON sprint (project_id) WHERE state = 'active';
ALTER TABLE project DROP COLUMN parallel_sprints;
ALTER TABLE project DROP COLUMN delete_with_subtasks;
ALTER TABLE project DROP COLUMN release_with_open_issues;
