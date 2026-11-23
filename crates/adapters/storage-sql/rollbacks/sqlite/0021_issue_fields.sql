-- Undoes 0021_issue_fields (E4-2), so that the release before it opens the
-- database again without restoring a copy. It loses only what E4-2 added:
-- the assignee, the priority, the points, the labels and the dates of each
-- issue. The IssueFieldChanged events stay in change_event: the history is
-- append-only, and the release before E4-2 never reads them.

DROP INDEX issue_assignee;
DROP TABLE issue_label;
ALTER TABLE issue DROP COLUMN assignee_id;
ALTER TABLE issue DROP COLUMN priority;
ALTER TABLE issue DROP COLUMN points;
ALTER TABLE issue DROP COLUMN start_date;
ALTER TABLE issue DROP COLUMN due_date;
