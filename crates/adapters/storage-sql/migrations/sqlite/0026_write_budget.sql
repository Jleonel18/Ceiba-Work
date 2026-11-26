-- The budget of writes of each account on the routes with session (D51):
-- one fixed window per account, shared by every instance of the server.
-- Times in milliseconds since 1970 (UTC). No foreign key, like issue_writer.

CREATE TABLE write_budget (
    account_id        TEXT    NOT NULL PRIMARY KEY,
    window_started_ms INTEGER NOT NULL,
    spent             INTEGER NOT NULL
) STRICT;
