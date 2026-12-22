-- When what a person has not read in the bell goes to another channel, such
-- as email (E15-2, D75); whoever takes it moves it forward. NULL when it
-- does not: it was read or told already, or it is from before this.
ALTER TABLE notification ADD COLUMN relay_at TEXT;

CREATE INDEX notification_relay_at ON notification (relay_at) WHERE relay_at IS NOT NULL;

-- What each person wants of the emails of an organization (E15-3). Without
-- a row, the defaults.
CREATE TABLE email_preference (
    account_id      TEXT    NOT NULL REFERENCES account (id),
    organization_id TEXT    NOT NULL REFERENCES organization (id),
    wanted          INTEGER NOT NULL CHECK (wanted IN (0, 1)),
    language        TEXT    NOT NULL CHECK (language IN ('es', 'en')),
    PRIMARY KEY (account_id, organization_id)
) STRICT;
