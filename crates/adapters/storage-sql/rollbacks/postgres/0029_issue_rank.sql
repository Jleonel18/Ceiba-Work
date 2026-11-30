-- Undoes 0029_issue_rank (E5-4).
DROP INDEX issue_rank_per_project;
ALTER TABLE issue DROP COLUMN rank;
