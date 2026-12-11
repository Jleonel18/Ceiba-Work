-- no-transaction
-- The local account of local mode (E13-1, D63) has no password: the hash
-- becomes optional. SQLite cannot drop a NOT NULL, so the table is rebuilt
-- with the same columns, in the same order, and the same index.
--
-- Six tables refer to `account`, and dropping it with the references on
-- would break them even for an instant, which SQLite refuses inside a
-- transaction. So this migration runs without sqlx's transaction and follows
-- SQLite's own procedure: references off, the rebuild in a transaction of
-- its own, references on. The rows keep their ids, so every reference finds
-- its account again. If the process stops after the commit and before sqlx
-- records the migration, running it again rebuilds the table once more,
-- with the same result.
PRAGMA foreign_keys = OFF;
BEGIN IMMEDIATE;
CREATE TABLE account_d63 (
    id                 TEXT    NOT NULL PRIMARY KEY,
    username           TEXT    NOT NULL UNIQUE,
    -- NULL only for the local account, which never logs in.
    password_hash      TEXT,
    active             INTEGER NOT NULL CHECK (active IN (0, 1)),
    created_at         TEXT    NOT NULL,
    updated_at         TEXT    NOT NULL,
    credential_version INTEGER NOT NULL DEFAULT 1,
    email              TEXT
) STRICT;
INSERT INTO account_d63 (id, username, password_hash, active, created_at, updated_at,
                         credential_version, email)
SELECT id, username, password_hash, active, created_at, updated_at, credential_version, email
FROM account;
DROP TABLE account;
ALTER TABLE account_d63 RENAME TO account;
CREATE UNIQUE INDEX account_email ON account (email);
COMMIT;
PRAGMA foreign_keys = ON;
