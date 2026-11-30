-- The position of an issue among the issues of its project (E5-4, D54): a
-- fractional index compared byte by byte, so a move places an issue between
-- two neighbours without renumbering the others, and no two issues of a
-- project share a rank.
--
-- SQLite only adds a NOT NULL column with a default. The default is never
-- used: the migration fills every row below, creating an issue always
-- writes its rank, and an empty rank is not valid, so a row left without one
-- is a visible error instead of a silent order.
ALTER TABLE issue ADD COLUMN rank TEXT NOT NULL DEFAULT '';

-- The order the issues of a project get when ranks arrive: their number, so
-- the board and the lists look the same as they did before. The trailing
-- `i` keeps the text from ending in `0`, which no valid rank does, and keeps
-- the order of the numbers at a fixed width.
UPDATE issue SET rank = printf('%010di', number);

CREATE UNIQUE INDEX issue_rank_per_project ON issue (project_id, rank);
