-- The limit of issues of a column of the board (E5-2, D99): null without
-- one. It belongs to the column.
ALTER TABLE board_column ADD COLUMN wip_limit INTEGER
    CHECK (wip_limit BETWEEN 1 AND 999);
