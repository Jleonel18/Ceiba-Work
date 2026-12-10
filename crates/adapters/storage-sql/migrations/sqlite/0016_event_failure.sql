-- Waiting before the next attempt of an event whose handler failed (decision
-- D29): per subscriber and event, how many times it has failed and when it
-- may be tried again. While `retry_at` is in the future the event is not
-- pending for that subscriber. Delivering the event deletes its row.
CREATE TABLE event_failure (
    subscriber TEXT    NOT NULL,
    event_id   TEXT    NOT NULL REFERENCES change_event (id),
    attempts   INTEGER NOT NULL CHECK (attempts > 0),
    retry_at   TEXT    NOT NULL,
    PRIMARY KEY (subscriber, event_id)
) STRICT;
