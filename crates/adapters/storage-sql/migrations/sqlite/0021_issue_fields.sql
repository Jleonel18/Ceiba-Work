-- The fields an issue gets after it is created (E4-2): its assignee, its
-- priority, its points, its labels and its dates. The epic of a story, a
-- task or a bug is its parent, which E4-1 already stores.

ALTER TABLE issue ADD COLUMN assignee_id TEXT;
ALTER TABLE issue ADD COLUMN priority TEXT
    CHECK (priority IN ('lowest', 'low', 'medium', 'high', 'highest'));
ALTER TABLE issue ADD COLUMN points INTEGER CHECK (points >= 0);
ALTER TABLE issue ADD COLUMN start_date TEXT;
ALTER TABLE issue ADD COLUMN due_date TEXT;

-- A label is of one issue, without repeats within it (E4-2).
CREATE TABLE issue_label (
    issue_id TEXT NOT NULL REFERENCES issue (id) ON DELETE CASCADE,
    label    TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 32),
    PRIMARY KEY (issue_id, label)
) STRICT;

CREATE INDEX issue_assignee ON issue (assignee_id);
