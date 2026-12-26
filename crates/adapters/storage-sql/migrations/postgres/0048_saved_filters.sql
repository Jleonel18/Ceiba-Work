-- The saved filters of each project (E8-2): a search kept with a name and the
-- columns it is shown with. `query` is its canonical English text and
-- `columns` the names of the columns, separated by commas. Names may repeat.
CREATE TABLE saved_filter (
    id              uuid        NOT NULL PRIMARY KEY,
    organization_id uuid        NOT NULL,
    project_id      uuid        NOT NULL,
    owner_id        uuid        NOT NULL,
    name            text        NOT NULL,
    query           text        NOT NULL,
    columns         text        NOT NULL,
    shared          boolean     NOT NULL,
    revision        bigint      NOT NULL,
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL
);

-- To list those of a project, and to count those of a person in it.
CREATE INDEX saved_filter_owner ON saved_filter (project_id, owner_id);
