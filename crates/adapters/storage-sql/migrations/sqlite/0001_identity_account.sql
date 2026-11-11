-- Accounts of the identity module. Columns are added by the story that
-- first needs them; this is what E1-1 stores.
CREATE TABLE account (
    id            TEXT    NOT NULL PRIMARY KEY,
    username      TEXT    NOT NULL UNIQUE,
    password_hash TEXT    NOT NULL,
    server_role   TEXT    NOT NULL CHECK (server_role IN ('admin', 'user')),
    active        INTEGER NOT NULL CHECK (active IN (0, 1))
) STRICT;
