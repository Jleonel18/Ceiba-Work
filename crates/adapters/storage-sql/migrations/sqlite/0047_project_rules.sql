-- The rules of a project (E2-6, D86), with those every project had by
-- default. How many sprints may be active at a time is one of them, so the
-- index that allowed only one goes: starting a sprint checks it.
ALTER TABLE project ADD COLUMN parallel_sprints INTEGER NOT NULL DEFAULT 0
    CHECK (parallel_sprints IN (0, 1));
ALTER TABLE project ADD COLUMN delete_with_subtasks INTEGER NOT NULL DEFAULT 1
    CHECK (delete_with_subtasks IN (0, 1));
ALTER TABLE project ADD COLUMN release_with_open_issues INTEGER NOT NULL DEFAULT 1
    CHECK (release_with_open_issues IN (0, 1));
DROP INDEX sprint_one_active_per_project;
-- The active sprints of a project, to start another.
CREATE INDEX sprint_active ON sprint (project_id) WHERE state = 'active';
