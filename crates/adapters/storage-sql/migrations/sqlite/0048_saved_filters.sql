-- The saved filters of each project (E8-2): a search kept with a name and the
-- columns it is shown with. `query` is its canonical English text and
-- `columns` the names of the columns, separated by commas. Names may repeat.
CREATE TABLE saved_filter (
    id              TEXT    NOT NULL PRIMARY KEY,
    organization_id TEXT    NOT NULL,
    project_id      TEXT    NOT NULL,
    owner_id        TEXT    NOT NULL,
    name            TEXT    NOT NULL,
    query           TEXT    NOT NULL,
    columns         TEXT    NOT NULL,
    shared          INTEGER NOT NULL CHECK (shared IN (0, 1)),
    revision        INTEGER NOT NULL,
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL
) STRICT;

-- To list those of a project, and to count those of a person in it.
CREATE INDEX saved_filter_owner ON saved_filter (project_id, owner_id);
