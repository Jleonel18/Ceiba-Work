-- Undoes 0023_issue_deleted (D48), so that the release before it opens the
-- database again without restoring a copy. That release does not know of
-- deleted issues and would show them as alive, so they go for good, with
-- their labels. The IssueDeleted events stay in change_event: the history is
-- append-only, and the release before E4-8 never reads them.

DELETE FROM issue_label
WHERE issue_id IN (SELECT id FROM issue WHERE deleted_at IS NOT NULL);
DELETE FROM issue WHERE deleted_at IS NOT NULL;
ALTER TABLE issue DROP COLUMN deleted_at;
