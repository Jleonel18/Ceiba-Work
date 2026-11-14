-- Adding and removing project members (E3-1, D25). members_revision grows
-- by one with every change of the members of a project (optimistic
-- locking), apart from revision so that numbering issues does not clash
-- with them; existing projects never changed their members. Removing
-- someone deletes their membership row: the events keep the history.
ALTER TABLE project ADD COLUMN members_revision INTEGER NOT NULL DEFAULT 1 CHECK (members_revision >= 1);
