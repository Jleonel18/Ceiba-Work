-- The budget of writes of each account on the routes with session (D51):
-- one fixed window per account, shared by every instance of the server.
-- Times in milliseconds since 1970 (UTC), from the database's own clock so
-- instances with skewed clocks still share one window. No foreign key, like
-- issue_writer.

CREATE TABLE write_budget (
    account_id        uuid   NOT NULL PRIMARY KEY,
    window_started_ms bigint NOT NULL,
    spent             bigint NOT NULL,
    -- When the last write was counted: the clock the answer is computed with.
    counted_at_ms     bigint NOT NULL
);
