-- Undoes 0046_versions (E7-1, D84). The versions of the projects and which
-- one each issue was in are lost. Their entries of the history stay in
-- change_event under a kind the release before does not ask for: it does not
-- know the field, and could not read the history of those issues at all.
-- Migrating again brings them back.
UPDATE change_event SET kind = 'IssueVersionChanged'
WHERE kind = 'IssueFieldChanged' AND json_extract(payload, '$.field') = 'version';
DROP TABLE issue_released_version;
DROP INDEX issue_version;
ALTER TABLE issue DROP COLUMN version_id;
DROP TABLE version;
