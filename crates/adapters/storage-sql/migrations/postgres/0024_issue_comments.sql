-- Comments of issues (E4-4, D49): the Markdown of each comment, as it was
-- written, with its author and its two moments. A comment belongs to an
-- issue of this same module, so it can refer to it with a foreign key; the
-- author is an account of identity and is kept only by its identifier,
-- without a foreign key to another module, like reporter_id in issue.

CREATE TABLE comment (
    id         uuid NOT NULL PRIMARY KEY,
    issue_id   uuid NOT NULL REFERENCES issue (id) ON DELETE CASCADE,
    author_id  uuid NOT NULL,
    body_md    text NOT NULL,
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);

-- Reads the comments of an issue from the oldest to the newest (D49).
CREATE INDEX comment_issue_created ON comment (issue_id, created_at);
