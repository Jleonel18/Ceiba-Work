-- Known devices of each account (E1-11): the browsers where it logged in
-- with the right password, OWASP's device cookie. The mark is never stored,
-- only its hash.
--
-- The device's own count of attempts is the three columns failures,
-- last_attempt_at and locked_until. With no count (after the right password,
-- or before any attempt) the three are empty together; with a count,
-- failures and last_attempt_at are set, and locked_until only if the
-- threshold was reached. The count fits the u32 of the domain.
-- last_used_at is the last time the right password was entered from it.
CREATE TABLE known_device (
    id              uuid        NOT NULL PRIMARY KEY,
    account_id      uuid        NOT NULL REFERENCES account (id),
    token_hash      text        NOT NULL UNIQUE,
    failures        bigint      CHECK (failures BETWEEN 1 AND 4294967295),
    last_attempt_at timestamptz,
    locked_until    timestamptz,
    created_at      timestamptz NOT NULL,
    last_used_at    timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL,
    CHECK ((failures IS NULL) = (last_attempt_at IS NULL)),
    CHECK (failures IS NOT NULL OR locked_until IS NULL)
);

-- The devices of an account are listed, counted and forgotten together.
CREATE INDEX known_device_account_id ON known_device (account_id);
-- Forgetting the unused devices looks for old last uses.
CREATE INDEX known_device_last_used_at ON known_device (last_used_at);
