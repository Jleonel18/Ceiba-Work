-- The fields an issue gets after it is created (E4-2): its assignee, its
-- priority, its points, its labels and its dates. The epic of a story, a
-- task or a bug is its parent, which E4-1 already stores.

ALTER TABLE issue ADD COLUMN assignee_id uuid;
ALTER TABLE issue ADD COLUMN priority text
    CHECK (priority IN ('lowest', 'low', 'medium', 'high', 'highest'));
ALTER TABLE issue ADD COLUMN points integer CHECK (points >= 0);
ALTER TABLE issue ADD COLUMN start_date date;
ALTER TABLE issue ADD COLUMN due_date date;
ALTER TABLE issue ADD CONSTRAINT issue_dates_ordered
    CHECK (start_date IS NULL OR due_date IS NULL OR start_date <= due_date);

-- A label is of one issue, without repeats within it (E4-2).
CREATE TABLE issue_label (
    issue_id uuid NOT NULL REFERENCES issue (id) ON DELETE CASCADE,
    label    text NOT NULL CHECK (length(label) BETWEEN 1 AND 32),
    PRIMARY KEY (issue_id, label)
);

CREATE INDEX issue_assignee ON issue (assignee_id);
