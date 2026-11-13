-- Regenerating the team code (E1-8) is the first change of an organization
-- once founded. revision grows by one with every change (optimistic
-- locking), as it does for members; existing organizations never changed.
ALTER TABLE organization ADD COLUMN revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1);
