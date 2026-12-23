-- The repositories of GitHub each project is connected with (E12-1, D74),
-- and what of them names an issue (E12-2): a copy that GitHub can fill
-- again. The project belongs to another module, so it is not a reference.
CREATE TABLE github_repository (
    id              TEXT NOT NULL PRIMARY KEY,
    organization_id TEXT NOT NULL REFERENCES organization (id),
    project_id      TEXT NOT NULL,
    name            TEXT NOT NULL,
    -- The name in lower case: two that differ only in case are the same.
    canonical_name  TEXT NOT NULL,
    -- Sealed with the key of the installation, which is not here.
    token           TEXT NOT NULL,
    connected_by    TEXT NOT NULL REFERENCES account (id),
    connected_at    TEXT NOT NULL,
    synced_at       TEXT,
    problem         TEXT,
    -- When GitHub is asked next; whoever takes it moves it forward.
    next_sync_at    TEXT NOT NULL,
    UNIQUE (project_id, canonical_name)
) STRICT;

CREATE INDEX github_repository_next_sync_at ON github_repository (next_sync_at);

CREATE TABLE github_link (
    repository_id TEXT NOT NULL REFERENCES github_repository (id) ON DELETE CASCADE,
    kind          TEXT NOT NULL CHECK (kind IN ('pull', 'branch', 'commit')),
    -- The number of a pull request, the name of a branch, the hash of a commit.
    external_id   TEXT NOT NULL,
    issue_number  INTEGER NOT NULL,
    title         TEXT NOT NULL,
    url           TEXT NOT NULL,
    author        TEXT,
    updated_at    TEXT,
    -- Only of a pull request.
    state         TEXT,
    checks        TEXT,
    review        TEXT,
    PRIMARY KEY (repository_id, issue_number, kind, external_id)
) STRICT;
