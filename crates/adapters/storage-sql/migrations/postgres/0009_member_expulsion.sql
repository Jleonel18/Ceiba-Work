-- Expelling a member (E1-7): the member is kept, with its history, and
-- expelled_at says since when it is expelled. NULL means it is not; a
-- readmitted member goes back to NULL.
ALTER TABLE organization_member ADD COLUMN expelled_at timestamptz;
