-- Undoes 0030_issue_sprint (E6-2): the index goes before the column it
-- indexes, which SQLite refuses to drop otherwise. Every issue loses its
-- sprint; the IssueFieldChanged events of the sprint stay in change_event,
-- which the release before never reads as a sprint.
DROP INDEX issue_sprint;
ALTER TABLE issue DROP COLUMN sprint_id;
