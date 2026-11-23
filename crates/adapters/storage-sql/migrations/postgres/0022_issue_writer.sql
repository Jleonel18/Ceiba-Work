-- The copy of the writers of each project (D46): whether each account the
-- issues module has heard of may write in the issues of the project, as the
-- projects module answered the question numbered observation. Creating and
-- editing an issue look at it in their transaction; an account it does not
-- know of is not refused. An answer read earlier never replaces one read
-- later: the numbers come from issue_writer_observation, not from clocks.

CREATE TABLE issue_writer (
    project_id  uuid        NOT NULL,
    account_id  uuid        NOT NULL,
    may_write   boolean     NOT NULL,
    observation bigint      NOT NULL CHECK (observation >= 1),
    PRIMARY KEY (project_id, account_id)
);

-- The numbers of the questions: a sequence never gives the same number
-- twice, whatever process asks.
CREATE SEQUENCE issue_writer_observation;
