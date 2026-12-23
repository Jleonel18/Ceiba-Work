-- Undoes 0041_issue_dependency (E4-9, D78). What blocks each issue is
-- lost. Its entries of the history stay in change_event under a kind the
-- release before does not ask for: it does not know the field, and could
-- not read the history of those issues at all. Migrating again brings them
-- back.
UPDATE change_event SET kind = 'IssueBlockedByChanged'
WHERE kind = 'IssueFieldChanged' AND json_extract(payload, '$.field') = 'blocked_by';
DROP TABLE issue_dependency;
