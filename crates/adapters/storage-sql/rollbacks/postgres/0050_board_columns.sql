-- Undoes 0050_board_columns (E5-5): the board goes back to one column per
-- status. The groupings and the names of the columns are lost.
ALTER TABLE status DROP COLUMN board_column;
DROP TABLE board_column;
