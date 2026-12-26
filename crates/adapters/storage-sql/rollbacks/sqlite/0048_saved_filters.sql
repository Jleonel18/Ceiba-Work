-- Undoes 0048_saved_filters (E8-2). The saved filters are lost; their events
-- stay in change_event, which the release before never reads.
DROP TABLE saved_filter;
