-- Leaving an organization on one's own (E18-9, D109): the member is kept, with
-- its history, and left_at says since when it is gone. NULL means it is not.
-- Whoever is gone is not expelled, and comes back with the team code; whoever
-- is kept from coming back is expelled and no longer gone.
ALTER TABLE organization_member
    ADD COLUMN left_at timestamptz CHECK (left_at IS NULL OR expelled_at IS NULL);
