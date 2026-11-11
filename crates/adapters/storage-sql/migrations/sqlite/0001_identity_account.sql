-- Accounts of the identity module. Columns are added by the story that
-- first needs them; this is what E1-1 stores.
--
-- Instants are text in UTC: 2026-11-10T15:00:00.000Z.
CREATE TABLE account (
    id            TEXT    NOT NULL PRIMARY KEY,
    username      TEXT    NOT NULL UNIQUE,
    password_hash TEXT    NOT NULL,
    server_role   TEXT    NOT NULL CHECK (server_role IN ('admin', 'user')),
    active        INTEGER NOT NULL CHECK (active IN (0, 1)),
    created_at    TEXT    NOT NULL,
    updated_at    TEXT    NOT NULL
) STRICT;
