-- Undoes 0051_column_limit (E5-2): the columns of the board are left
-- without limits, which are lost.
ALTER TABLE board_column DROP COLUMN wip_limit;
