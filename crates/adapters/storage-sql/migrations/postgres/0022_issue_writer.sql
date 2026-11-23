-- The copy of the writers of each project (D46): whether each account the
-- issues module has heard of may write in the issues of the project, as the
-- projects module answered it when asked at observed_at. Creating and
-- editing an issue look at it in their transaction; an account it does not
-- know of is not refused. An answer read earlier never replaces one read
-- later.

CREATE TABLE issue_writer (
    project_id  uuid        NOT NULL,
    account_id  uuid        NOT NULL,
    may_write   boolean     NOT NULL,
    observed_at timestamptz NOT NULL,
    PRIMARY KEY (project_id, account_id)
);
