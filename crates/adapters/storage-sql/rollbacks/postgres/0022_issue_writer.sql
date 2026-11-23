-- Undoes 0022_issue_writer (D46). The copy of the writers is rebuilt from
-- the membership events of projects when the migration is applied again:
-- the subscriber issues.project-writers has handled them, so they are
-- delivered again only if its rows of event_delivery go too.

DROP TABLE issue_writer;
DROP SEQUENCE issue_writer_observation;
DELETE FROM event_delivery WHERE subscriber = 'issues.project-writers';
DELETE FROM event_failure WHERE subscriber = 'issues.project-writers';
