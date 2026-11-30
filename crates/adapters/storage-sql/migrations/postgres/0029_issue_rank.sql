-- The position of an issue among the issues of its project (E5-4, D54): a
-- fractional index compared byte by byte, so a move places an issue between
-- two neighbours without renumbering the others, and no two issues of a
-- project share a rank. The column is `text COLLATE "C"` so that it orders
-- like the text of SQLite, and not with the rules of the language.
ALTER TABLE issue ADD COLUMN rank text COLLATE "C";

-- The order the issues of a project get when ranks arrive: their number, so
-- the board and the lists look the same as they did before. The trailing
-- `i` keeps the text from ending in `0`, which no valid rank does, and keeps
-- the order of the numbers at a fixed width.
UPDATE issue SET rank = lpad(number::text, 10, '0') || 'i';

ALTER TABLE issue ALTER COLUMN rank SET NOT NULL;

CREATE UNIQUE INDEX issue_rank_per_project ON issue (project_id, rank);
