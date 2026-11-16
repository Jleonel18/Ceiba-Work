-- Login attempts in a row per username (E1-11, D28): every attempt is
-- counted before its password is checked, and the right password deletes
-- the row. locked_until is the end of the wait, if the threshold was
-- reached. The count fits the u32 of the domain.
--
-- No foreign key to account, on purpose: a username that no account has is
-- counted too, so the answers never tell who has an account. The username
-- is kept as typed.
CREATE TABLE login_attempt (
    username        text        NOT NULL PRIMARY KEY,
    failures        bigint      NOT NULL CHECK (failures BETWEEN 1 AND 4294967295),
    last_attempt_at timestamptz NOT NULL,
    locked_until    timestamptz,
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL
);

-- Forgetting the idle rows looks for old last attempts.
CREATE INDEX login_attempt_last_attempt_at ON login_attempt (last_attempt_at);
