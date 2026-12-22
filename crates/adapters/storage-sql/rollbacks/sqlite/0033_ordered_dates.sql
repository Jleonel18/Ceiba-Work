-- Undoes 0033_ordered_dates (D67): no data changes.
DROP TRIGGER issue_dates_ordered_on_insert;
DROP TRIGGER issue_dates_ordered_on_update;
DROP TRIGGER sprint_dates_ordered_on_insert;
DROP TRIGGER sprint_dates_ordered_on_update;
