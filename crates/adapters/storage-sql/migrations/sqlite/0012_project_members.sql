-- Adding and removing project members (E3-1, D25).
--
-- admission_revision is the revision at which the current period of a
-- member in the organization began: when it joined, or when it was last
-- readmitted. Whatever the projects module granted before it no longer
-- counts. Existing members start from their current revision: anything
-- already granted to someone who is not expelled stays valid.
ALTER TABLE organization_member ADD COLUMN admission_revision INTEGER NOT NULL DEFAULT 1 CHECK (admission_revision >= 1);
UPDATE organization_member SET admission_revision = revision;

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
    -- admission_revision of the member when the copy was taken.
    admission       INTEGER NOT NULL CHECK (admission >= 0),
    PRIMARY KEY (organization_id, account_id)
) STRICT;

-- The copy starts from what is stored today. This is the only place that
-- reads the identity tables, once; if the identity module ever lives in
-- another database, the copy is filled by replaying its events instead.
INSERT INTO organization_standing (organization_id, account_id, may_work, version, admission)
SELECT organization_member.organization_id,
       organization_member.account_id,
       organization_member.expelled_at IS NULL AND account.active = 1,
       organization_member.revision,
       organization_member.admission_revision
FROM organization_member
JOIN account ON account.id = organization_member.account_id;

-- Each project membership keeps the admission of its account in the
-- organization when it was granted: it only counts within that admission
-- (D25). Existing memberships take the current admission of their
-- account, so they keep counting while it is not expelled; those of an
-- expelled account stop counting for good when it is readmitted, without
-- touching them here. 0 when the account is not a member of the
-- organization.
ALTER TABLE membership ADD COLUMN admission INTEGER NOT NULL DEFAULT 0 CHECK (admission >= 0);
UPDATE membership
SET admission = coalesce(
    (SELECT organization_member.admission_revision
     FROM project
     JOIN organization_member ON organization_member.organization_id = project.organization_id
     WHERE project.id = membership.project_id
       AND organization_member.account_id = membership.account_id),
    0);
