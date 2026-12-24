-- Undoes 0045_project_template (E2-7, D83). The projects of the other
-- templates stay, with their statuses and their issues, and say Scrum: the
-- release before does not know the others and could not read them, nor the
-- events of their creation.
UPDATE change_event SET payload = jsonb_set(payload, '{template}', '"scrum"')
WHERE kind = 'ProjectCreated' AND payload ->> 'template' <> 'scrum';
UPDATE project SET template = 'scrum' WHERE template <> 'scrum';
ALTER TABLE project DROP CONSTRAINT project_template_check;
ALTER TABLE project ADD CONSTRAINT project_template_check CHECK (template IN ('scrum'));
