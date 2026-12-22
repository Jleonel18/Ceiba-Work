-- A start never after its end, in the storage too, on both engines (D67).
-- PostgreSQL already checks the dates of an issue (0021). SQLite cannot add
-- a CHECK to a table without rebuilding it, so triggers refuse the same
-- rows; dates are 'YYYY-MM-DD' text, which compares in order. Rebuilding one
-- of these tables later drops its triggers: create them again.

CREATE TRIGGER issue_dates_ordered_on_insert
BEFORE INSERT ON issue
WHEN NEW.start_date IS NOT NULL AND NEW.due_date IS NOT NULL AND NEW.start_date > NEW.due_date
BEGIN
    SELECT RAISE(ABORT, 'issue_dates_ordered');
END;

CREATE TRIGGER issue_dates_ordered_on_update
BEFORE UPDATE OF start_date, due_date ON issue
WHEN NEW.start_date IS NOT NULL AND NEW.due_date IS NOT NULL AND NEW.start_date > NEW.due_date
BEGIN
    SELECT RAISE(ABORT, 'issue_dates_ordered');
END;

CREATE TRIGGER sprint_dates_ordered_on_insert
BEFORE INSERT ON sprint
WHEN NEW.start_date IS NOT NULL AND NEW.end_date IS NOT NULL AND NEW.start_date > NEW.end_date
BEGIN
    SELECT RAISE(ABORT, 'sprint_dates_ordered');
END;

CREATE TRIGGER sprint_dates_ordered_on_update
BEFORE UPDATE OF start_date, end_date ON sprint
WHEN NEW.start_date IS NOT NULL AND NEW.end_date IS NOT NULL AND NEW.start_date > NEW.end_date
BEGIN
    SELECT RAISE(ABORT, 'sprint_dates_ordered');
END;
