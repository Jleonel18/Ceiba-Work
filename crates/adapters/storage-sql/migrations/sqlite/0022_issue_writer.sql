-- The copy of the writers of each project (D46): whether each account the
-- issues module has heard of may write in the issues of the project, as the
-- projects module answered the question numbered observation. Creating and
-- editing an issue look at it in their transaction; an account it does not
-- know of is not refused. An answer read earlier never replaces one read
-- later: the numbers come from issue_writer_observation, not from clocks.

CREATE TABLE issue_writer (
    project_id  TEXT    NOT NULL,
    account_id  TEXT    NOT NULL,
    may_write   INTEGER NOT NULL CHECK (may_write IN (0, 1)),
    observation INTEGER NOT NULL CHECK (observation >= 1),
    PRIMARY KEY (project_id, account_id)
) STRICT;

-- The numbers of the questions: one row, which only grows. A question takes
-- the next number in one statement, so two never get the same one.
CREATE TABLE issue_writer_observation (
    id   INTEGER NOT NULL PRIMARY KEY CHECK (id = 1),
    last INTEGER NOT NULL CHECK (last >= 0)
) STRICT;
INSERT INTO issue_writer_observation (id, last) VALUES (1, 0);
