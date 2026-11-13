-- Organizations and their members (D22). An account is global in the server
-- and has no role of its own; its role lives in each membership. The team
-- code moves from the server to its organization.
CREATE TABLE organization (
    id         uuid        NOT NULL PRIMARY KEY,
    name       text        NOT NULL,
    -- Readable on purpose, as it is shown (D19); unique in the server.
    team_code  text        NOT NULL UNIQUE,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);

-- created_at is when the account joined the organization. revision grows by
-- one with every change of the member (optimistic locking).
CREATE TABLE organization_member (
    organization_id uuid        NOT NULL REFERENCES organization (id),
    account_id      uuid        NOT NULL REFERENCES account (id),
    role            text        NOT NULL CHECK (role IN ('owner', 'admin', 'member')),
    revision        bigint      NOT NULL CHECK (revision >= 1),
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL,
    PRIMARY KEY (organization_id, account_id)
);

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
-- rest random (gen_random_uuid exists since PostgreSQL 13).
CREATE TEMPORARY TABLE converted_owner ON COMMIT DROP AS
SELECT id, username
FROM account
WHERE server_role = 'admin'
ORDER BY active DESC, created_at, id
LIMIT 1;

INSERT INTO organization (id, name, team_code, created_at, updated_at)
SELECT (substr(instant, 1, 8) || '-' || substr(instant, 9, 4)
            || '-7' || substr(random_hex, 1, 3)
            || '-' || substr('89ab', floor(random() * 4)::int + 1, 1) || substr(random_hex, 4, 3)
            || '-' || substr(random_hex, 7, 12))::uuid,
       'Organización de ' || owner.username,
       settings.team_code,
       settings.created_at,
       settings.created_at
FROM (
    SELECT team_code,
           created_at,
           lpad(to_hex(floor(extract(epoch FROM created_at) * 1000)::bigint), 12, '0') AS instant,
           replace(gen_random_uuid()::text, '-', '') AS random_hex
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

-- The role of the server and its single row of settings are gone.
ALTER TABLE account DROP COLUMN server_role;
DROP TABLE instance_settings;
