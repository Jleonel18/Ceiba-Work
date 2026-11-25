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