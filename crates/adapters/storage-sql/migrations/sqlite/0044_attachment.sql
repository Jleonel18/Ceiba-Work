-- Files attached to issues (E4-6, D82). Whoever uploaded one is an account
-- of identity, kept only by its identifier, like author_id in comment.
CREATE TABLE attachment (
    id          TEXT NOT NULL PRIMARY KEY,
    issue_id    TEXT NOT NULL REFERENCES issue (id) ON DELETE CASCADE,
    uploader_id TEXT NOT NULL,
    file_name   TEXT NOT NULL,
    media_type  TEXT NOT NULL,
    size_bytes  INTEGER NOT NULL,
    created_at  TEXT NOT NULL
) STRICT;

-- Reads the files of an issue from the oldest to the newest.
CREATE INDEX attachment_issue_created ON attachment (issue_id, created_at);

-- The content of each file, apart: listing the files never reads it.
CREATE TABLE attachment_content (
    attachment_id TEXT NOT NULL PRIMARY KEY REFERENCES attachment (id) ON DELETE CASCADE,
    content       BLOB NOT NULL
) STRICT;
