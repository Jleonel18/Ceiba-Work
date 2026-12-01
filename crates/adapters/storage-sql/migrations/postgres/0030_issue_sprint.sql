-- The sprint of an issue (E6-2, D55): the identifier of a sprint of the
-- planning module, without a foreign key between modules, as `status_id`.
-- Only a story, a task or a bug has one; a subtask is where its parent is.
-- Every issue that already exists stays without a sprint, in the backlog.
ALTER TABLE issue ADD COLUMN sprint_id uuid;

-- The issues of a sprint, for the board of the active sprint and for
-- closing a sprint (E6-3).
CREATE INDEX issue_sprint ON issue (project_id, sprint_id);
