-- A start never after its end, in the storage too, on both engines (D67).
-- The dates of an issue are checked since 0021; this adds the ones of a
-- sprint. NOT VALID checks every row written from now on, not the ones
-- already stored, as the triggers of SQLite do: a row stored wrong by other
-- means does not keep the server from starting.
ALTER TABLE sprint ADD CONSTRAINT sprint_dates_ordered
    CHECK (start_date IS NULL OR end_date IS NULL OR start_date <= end_date) NOT VALID;
