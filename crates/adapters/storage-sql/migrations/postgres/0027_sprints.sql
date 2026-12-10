-- The planning iterations of each project (E6-1).
CREATE TABLE sprint (
    id              uuid        NOT NULL PRIMARY KEY,
    organization_id uuid        NOT NULL,
    project_id      uuid        NOT NULL,
    name            text        NOT NULL,
    goal            text,
    start_date      date,
    end_date        date,
    state           text        NOT NULL,
    revision        bigint      NOT NULL,
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL
);

CREATE INDEX sprint_project_created ON sprint (project_id, created_at, id);