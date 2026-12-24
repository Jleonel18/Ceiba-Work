-- The rules of a project (E2-6, D86), with those every project had by
-- default. How many sprints may be active at a time is one of them, so the
-- index that allowed only one goes: starting a sprint checks it.
ALTER TABLE project ADD COLUMN parallel_sprints boolean NOT NULL DEFAULT false;
ALTER TABLE project ADD COLUMN delete_with_subtasks boolean NOT NULL DEFAULT true;
ALTER TABLE project ADD COLUMN release_with_open_issues boolean NOT NULL DEFAULT true;
DROP INDEX sprint_one_active_per_project;
-- The active sprints of a project, to start another.
CREATE INDEX sprint_active ON sprint (project_id) WHERE state = 'active';
