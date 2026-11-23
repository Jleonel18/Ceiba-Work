-- The copy of the writers of each project (D46): whether each account the
-- issues module has heard of may write in the issues of the project, as the
-- projects module answered it last. Creating and
-- editing an issue look at it in their transaction; an account it does not
-- know of is not refused. A refresh asks projects and records its answer with
-- the copy of the project held alone, so the answer recorded last is the one
-- asked last.

CREATE TABLE issue_writer (
    project_id  TEXT    NOT NULL,
    account_id  TEXT    NOT NULL,
    may_write   INTEGER NOT NULL CHECK (may_write IN (0, 1)),
    PRIMARY KEY (project_id, account_id)
) STRICT;

