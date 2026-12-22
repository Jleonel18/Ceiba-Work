-- Changing a project (E2-4) and deleting it (E2-3), D68.
--
-- project_key holds every key a project has or had, so a key that a change
-- leaves behind stays its own (D10) and one constraint decides who has a
-- key in an organization. Existing projects start with the one they have.
-- project.key is the current one.
CREATE TABLE project_key (
    organization_id TEXT NOT NULL REFERENCES organization (id),
    key             TEXT NOT NULL CHECK (length(key) BETWEEN 2 AND 10),
    project_id      TEXT NOT NULL REFERENCES project (id),
    PRIMARY KEY (organization_id, key)
) STRICT;
INSERT INTO project_key (organization_id, key, project_id)
SELECT organization_id, key, id FROM project;
CREATE INDEX project_key_project_id ON project_key (project_id);

-- Plain text, up to 2000 characters; NULL when it has none.
ALTER TABLE project ADD COLUMN description TEXT;

-- What was deleted, when and by whom. The row of the project moves here, so
-- nothing that reads projects finds it and its keys and its code are free.
-- Its issues, sprints and workflow stay in their tables, out of reach.
CREATE TABLE deleted_project (
    id              TEXT NOT NULL PRIMARY KEY,
    organization_id TEXT NOT NULL REFERENCES organization (id),
    key             TEXT NOT NULL,
    name            TEXT NOT NULL,
    description     TEXT,
    template        TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    deleted_at      TEXT NOT NULL,
    deleted_by      TEXT NOT NULL
) STRICT;
