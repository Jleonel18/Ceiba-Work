-- Undoes 0032_local_account (E13-1, D63): the password hash is required
-- again. A database with the local account (a desktop's) cannot go back:
-- copying its row into the rebuilt table fails, and nothing changes. A
-- server's database never has one. The undo runs with the references off
-- and checks them all before committing (`SqliteStorage::undo_migration`).
CREATE TABLE account_before_d63 (
    id                 TEXT    NOT NULL PRIMARY KEY,
    username           TEXT    NOT NULL UNIQUE,
    password_hash      TEXT    NOT NULL,
    active             INTEGER NOT NULL CHECK (active IN (0, 1)),
    created_at         TEXT    NOT NULL,
    updated_at         TEXT    NOT NULL,
    credential_version INTEGER NOT NULL DEFAULT 1,
    email              TEXT
) STRICT;
INSERT INTO account_before_d63 (id, username, password_hash, active, created_at, updated_at,
                                credential_version, email)
SELECT id, username, password_hash, active, created_at, updated_at, credential_version, email
FROM account;
DROP TABLE account;
ALTER TABLE account_before_d63 RENAME TO account;
CREATE UNIQUE INDEX account_email ON account (email);
