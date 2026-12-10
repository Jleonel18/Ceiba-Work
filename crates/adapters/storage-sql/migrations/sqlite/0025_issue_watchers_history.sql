-- Watch preferences and the indexed issue identifier used to read history
-- (E4-7, D50). The preference is scoped to an issue; account ids are kept
-- without a foreign key to identity, like comment authors.

CREATE TABLE watcher (
    issue_id   TEXT NOT NULL REFERENCES issue (id) ON DELETE CASCADE,
    account_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (issue_id, account_id)
) STRICT;

CREATE INDEX watcher_issue_created ON watcher (issue_id, created_at, account_id);

ALTER TABLE change_event
    ADD COLUMN issue_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.issue_id')) VIRTUAL;

CREATE INDEX change_event_issue_occurred ON change_event (issue_id, occurred_at);

-- Applied again after `undo-migration 25`: the preferences come back from
-- their events, which the undo keeps (D50). For each issue and account the
-- last IssueWatched or IssueUnwatched decides; nothing on a new database.
WITH ranked AS (
    SELECT issue_id,
           json_extract(payload, '$.account_id') AS account_id,
           kind,
           occurred_at,
           ROW_NUMBER() OVER (
               PARTITION BY issue_id, json_extract(payload, '$.account_id')
               ORDER BY occurred_at DESC, id DESC
           ) AS position
    FROM change_event
    WHERE kind IN ('IssueWatched', 'IssueUnwatched')
)
INSERT INTO watcher (issue_id, account_id, created_at, updated_at)
SELECT issue_id, account_id, occurred_at, occurred_at
FROM ranked
WHERE position = 1
  AND kind = 'IssueWatched'
  AND issue_id IN (SELECT id FROM issue);
