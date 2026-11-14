-- Adding and removing project members (E3-1, D25).
--
-- members_revision grows by one with every change of the members of a
-- project (optimistic locking), apart from revision so that numbering
-- issues does not clash with them; existing projects never changed their
-- members. Removing someone deletes their membership row: the events keep
-- the history.
ALTER TABLE project ADD COLUMN members_revision INTEGER NOT NULL DEFAULT 1 CHECK (members_revision >= 1);

-- The projects module's own copy of whether an account may work in an
-- organization (OrganizationStanding), refreshed from the identity module
-- every time a membership changes there. Saving members checks it in the
-- same transaction, so the module never reads the identity tables. version
-- is the revision of the membership in the identity module: a row is only
-- replaced by a greater version. No foreign keys: it holds identifiers of
-- another module, which may one day live elsewhere.
CREATE TABLE organization_standing (
    organization_id TEXT    NOT NULL,
    account_id      TEXT    NOT NULL,
    may_work        INTEGER NOT NULL CHECK (may_work IN (0, 1)),
    version         INTEGER NOT NULL CHECK (version >= 0),
    PRIMARY KEY (organization_id, account_id)
) STRICT;

-- The copy starts from what is stored today. This is the only place that
-- reads the identity tables, once; if the identity module ever lives in
-- another database, the copy is filled by replaying its events instead.
INSERT INTO organization_standing (organization_id, account_id, may_work, version)
SELECT organization_member.organization_id,
       organization_member.account_id,
       organization_member.expelled_at IS NULL AND account.active = 1,
       organization_member.revision
FROM organization_member
JOIN account ON account.id = organization_member.account_id;
