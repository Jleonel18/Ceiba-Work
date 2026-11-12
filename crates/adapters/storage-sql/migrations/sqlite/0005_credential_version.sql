-- Credential version (E1-4). It grows by one with every password change of
-- the account. A session keeps the version it was started with and only works
-- while the account is still at it, so a login checked against an old
-- password never works, and an older copy of the account never overwrites a
-- password change.
ALTER TABLE account ADD COLUMN credential_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE session ADD COLUMN credential_version INTEGER NOT NULL DEFAULT 1;
