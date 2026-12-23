-- The issues that must be done before another (E4-9, D78), of the same
-- project. The rows go with either issue when it is deleted (E4-8).
CREATE TABLE issue_dependency (
    blocked_id TEXT NOT NULL REFERENCES issue (id) ON DELETE CASCADE,
    blocker_id TEXT NOT NULL REFERENCES issue (id) ON DELETE CASCADE,
    PRIMARY KEY (blocked_id, blocker_id),
    CHECK (blocked_id <> blocker_id)
) STRICT;

-- What an issue blocks, to forget it when it is deleted.
CREATE INDEX issue_dependency_blocker ON issue_dependency (blocker_id);

-- The entries of the history that undoing this migration put aside.
UPDATE change_event SET kind = 'IssueFieldChanged'
WHERE kind = 'IssueBlockedByChanged';
