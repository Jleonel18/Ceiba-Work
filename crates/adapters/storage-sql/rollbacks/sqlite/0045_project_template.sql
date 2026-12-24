-- Undoes 0045_project_template (E2-7, D83). The projects of the other
-- templates stay, with their statuses and their issues, and say Scrum: the
-- release before does not know the others and could not read them, nor the
-- events of their creation.
-- The undo runs with the references off and checks them all before
-- committing (`SqliteStorage::undo_migration`).
UPDATE change_event SET payload = json_set(payload, '$.template', 'scrum')
WHERE kind = 'ProjectCreated' AND payload ->> 'template' <> 'scrum';
CREATE TABLE project_before_d83 (
    id               TEXT    NOT NULL PRIMARY KEY,
    organization_id  TEXT    NOT NULL REFERENCES organization (id),
    -- 2 to 10 capital letters and digits, starting with a letter.
    key              TEXT    NOT NULL CHECK (length(key) BETWEEN 2 AND 10),
    name             TEXT    NOT NULL,
    template         TEXT    NOT NULL CHECK (template IN ('scrum')),
    revision         INTEGER NOT NULL CHECK (revision >= 1),
    created_at       TEXT    NOT NULL,
    updated_at       TEXT    NOT NULL,
    members_revision INTEGER NOT NULL DEFAULT 1 CHECK (members_revision >= 1),
    code             TEXT    NOT NULL DEFAULT '',
    description      TEXT,
    UNIQUE (organization_id, key)
) STRICT;
INSERT INTO project_before_d83 (id, organization_id, key, name, template, revision, created_at,
                                updated_at, members_revision, code, description)
SELECT id, organization_id, key, name, 'scrum', revision, created_at,
       updated_at, members_revision, code, description
FROM project;
DROP TABLE project;
ALTER TABLE project_before_d83 RENAME TO project;
CREATE UNIQUE INDEX project_code ON project (code);
