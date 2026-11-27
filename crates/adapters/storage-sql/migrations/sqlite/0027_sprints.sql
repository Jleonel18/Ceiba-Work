-- The planning iterations of each project (E6-1).
CREATE TABLE sprint (
    id              TEXT    NOT NULL PRIMARY KEY,
    organization_id TEXT    NOT NULL,
    project_id      TEXT    NOT NULL,
    name            TEXT    NOT NULL,
    goal            TEXT,
    start_date      TEXT,
    end_date        TEXT,
    state           TEXT    NOT NULL,
    revision        INTEGER NOT NULL,
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL
) STRICT;

CREATE INDEX sprint_project_created ON sprint (project_id, created_at, id);