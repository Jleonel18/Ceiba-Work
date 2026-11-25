-- Watch preferences and the indexed issue identifier used to read history
-- (E4-7, D50). The preference is scoped to an issue; account ids are kept
-- without a foreign key to identity, like comment authors.

CREATE TABLE watcher (
    issue_id   uuid NOT NULL REFERENCES issue (id) ON DELETE CASCADE,
    account_id uuid NOT NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    PRIMARY KEY (issue_id, account_id)
);

CREATE INDEX watcher_issue_created ON watcher (issue_id, created_at, account_id);

ALTER TABLE change_event
    ADD COLUMN issue_id text GENERATED ALWAYS AS (payload ->> 'issue_id') STORED;

CREATE INDEX change_event_issue_occurred ON change_event (issue_id, occurred_at);

-- Applied again after `undo-migration 25`: the preferences come back from
-- their events, which the undo keeps (D50). For each issue and account the
-- last IssueWatched or IssueUnwatched decides; nothing on a new database.
INSERT INTO watcher (issue_id, account_id, created_at, updated_at)
SELECT latest.issue_id::uuid, latest.account_id::uuid, latest.occurred_at, latest.occurred_at
FROM (
    SELECT DISTINCT ON (issue_id, payload ->> 'account_id')
           issue_id,
           payload ->> 'account_id' AS account_id,
           kind,
           occurred_at
    FROM change_event
    WHERE kind IN ('IssueWatched', 'IssueUnwatched')
    ORDER BY issue_id, payload ->> 'account_id', occurred_at DESC, id DESC
) latest
WHERE latest.kind = 'IssueWatched'
  AND latest.issue_id::uuid IN (SELECT id FROM issue);
