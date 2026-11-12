-- Organizations and their members (D22). An account is global in the server
-- and has no role of its own; its role lives in each membership. The team
-- code moves from the server to its organization.
--
-- Instants are text in UTC: 2026-11-10T15:00:00.000Z.
CREATE TABLE organization (
    id         TEXT NOT NULL PRIMARY KEY,
    name       TEXT NOT NULL,
    -- Readable on purpose, as it is shown (D19); unique in the server.
    team_code  TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

-- created_at is when the account joined the organization. revision grows by
-- one with every change of the member (optimistic locking).
CREATE TABLE organization_member (
    organization_id TEXT    NOT NULL REFERENCES organization (id),
    account_id      TEXT    NOT NULL REFERENCES account (id),
    role            TEXT    NOT NULL CHECK (role IN ('owner', 'admin', 'member')),
    revision        INTEGER NOT NULL CHECK (revision >= 1),
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL,
    PRIMARY KEY (organization_id, account_id)
) STRICT;

-- An organization never has two Owners.
CREATE UNIQUE INDEX organization_member_single_owner
    ON organization_member (organization_id) WHERE role = 'owner';

CREATE INDEX organization_member_account_id ON organization_member (account_id);

-- Converts a server that already has accounts: one organization with the
-- team code of the server. Its Owner is the oldest active admin (the oldest
-- admin, if none is active); the other admins become Admins and the users
-- Members. No event is stored: this changes the schema, it is not a fact of
-- the domain, and stored events are never touched.
--
-- The application generates every identifier, except this one: a UUID v7
-- whose instant is when the server's first account was created, with the
-- rest random.
CREATE TEMP TABLE converted_owner AS
SELECT id, username
FROM account
WHERE server_role = 'admin'
ORDER BY active DESC, created_at, id
LIMIT 1;

INSERT INTO organization (id, name, team_code, created_at, updated_at)
SELECT substr(instant, 1, 8) || '-' || substr(instant, 9, 4)
           || '-7' || substr(random_hex, 1, 3)
           || '-' || substr('89ab', (abs(random()) % 4) + 1, 1) || substr(random_hex, 4, 3)
           || '-' || substr(random_hex, 7, 12),
       'Organización de ' || owner.username,
       settings.team_code,
       settings.created_at,
       settings.created_at
FROM (
    SELECT team_code,
           created_at,
           printf('%012x', CAST(round((julianday(created_at) - 2440587.5) * 86400000) AS INTEGER))
               AS instant,
           lower(hex(randomblob(9))) AS random_hex
    FROM instance_settings
) AS settings
CROSS JOIN converted_owner AS owner;

INSERT INTO organization_member
    (organization_id, account_id, role, revision, created_at, updated_at)
SELECT organization.id,
       account.id,
       CASE
           WHEN account.id = (SELECT id FROM converted_owner) THEN 'owner'
           WHEN account.server_role = 'admin' THEN 'admin'
           ELSE 'member'
       END,
       1,
       account.created_at,
       account.created_at
FROM account
CROSS JOIN organization;

DROP TABLE converted_owner;

-- The role of the server and its single row of settings are gone.
ALTER TABLE account DROP COLUMN server_role;
DROP TABLE instance_settings;
