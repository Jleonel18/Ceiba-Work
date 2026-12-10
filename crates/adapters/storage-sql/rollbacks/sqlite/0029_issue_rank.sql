-- Undoes 0029_issue_rank (E5-4): the index goes before the column it
-- indexes, which SQLite refuses to drop otherwise.
DROP INDEX issue_rank_per_project;
ALTER TABLE issue DROP COLUMN rank;
