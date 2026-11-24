-- Deleted issues (E4-8, D48): the deletion is logical. A deleted issue keeps
-- its row and its number, which is never given again, and has the moment it
-- was deleted here. Every read and every save of the issues module looks only
-- at the rows where it is empty.

ALTER TABLE issue ADD COLUMN deleted_at timestamptz;
