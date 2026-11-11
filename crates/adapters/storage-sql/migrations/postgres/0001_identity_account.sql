-- Accounts of the identity module. Columns are added by the story that
-- first needs them; this is what E1-1 stores.
CREATE TABLE account (
    id            uuid        NOT NULL PRIMARY KEY,
    username      text        NOT NULL UNIQUE,
    password_hash text        NOT NULL,
    server_role   text        NOT NULL CHECK (server_role IN ('admin', 'user')),
    active        boolean     NOT NULL,
    created_at    timestamptz NOT NULL,
    updated_at    timestamptz NOT NULL
);
