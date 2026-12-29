-- To read what happened in one project (E10-2, D96). An index on what the
-- payload already says: no column, and no row is written again.
CREATE INDEX change_event_project_occurred ON change_event (json_extract(payload, '$.project_id'), occurred_at);
