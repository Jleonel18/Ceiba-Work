-- Settings of the server as a whole: always exactly one row, created with
-- the first account. Columns are added by the story that first needs them.
--
-- The team code is stored readable on purpose: the server admin has to be
-- able to see it to share it. It is an invitation, not a personal password.
CREATE TABLE instance_settings (
    id         INTEGER NOT NULL PRIMARY KEY CHECK (id = 1),
    team_code  TEXT    NOT NULL,
    created_at TEXT    NOT NULL,
    updated_at TEXT    NOT NULL
) STRICT;
