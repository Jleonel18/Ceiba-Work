-- The repositories of GitHub each project is connected with (E12-1, D74),
-- and what of them names an issue (E12-2): a copy that GitHub can fill
-- again. The project belongs to another module, so it is not a reference.
CREATE TABLE github_repository (
    id              uuid NOT NULL PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organization (id),
    project_id      uuid NOT NULL,
    name            text NOT NULL,
    -- The name in lower case: two that differ only in case are the same.
    canonical_name  text NOT NULL,
    -- Sealed with the key of the installation, which is not here.
    token           text NOT NULL,
    connected_by    uuid NOT NULL REFERENCES account (id),
    connected_at    timestamptz NOT NULL,
    synced_at       timestamptz,
    problem         text,
    -- When GitHub is asked next; whoever takes it moves it forward.
    next_sync_at    timestamptz NOT NULL,
    UNIQUE (project_id, canonical_name)
);

CREATE INDEX github_repository_next_sync_at ON github_repository (next_sync_at);

CREATE TABLE github_link (
    repository_id uuid NOT NULL REFERENCES github_repository (id) ON DELETE CASCADE,
    kind          text NOT NULL CHECK (kind IN ('pull', 'branch', 'commit')),
    -- The number of a pull request, the name of a branch, the hash of a commit.
    external_id   text NOT NULL,
    issue_number  bigint NOT NULL,
    title         text NOT NULL,
    url           text NOT NULL,
    author        text,
    updated_at    timestamptz,
    -- Only of a pull request.
    state         text,
    checks        text,
    review        text,
    PRIMARY KEY (repository_id, issue_number, kind, external_id)
);
