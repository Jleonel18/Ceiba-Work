-- At most one active sprint per project (E6-2, D53).
CREATE UNIQUE INDEX sprint_one_active_per_project ON sprint (project_id) WHERE state = 'active';