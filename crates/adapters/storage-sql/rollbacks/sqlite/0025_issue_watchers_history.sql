-- Undoes 0025_issue_watchers_history (D50). Watch preferences are lost;
-- issue events stay append-only.

DROP INDEX change_event_issue_occurred;
ALTER TABLE change_event DROP COLUMN issue_id;
DROP TABLE watcher;