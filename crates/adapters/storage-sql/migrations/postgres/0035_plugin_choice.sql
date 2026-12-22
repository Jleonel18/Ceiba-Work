-- What each organization uses Ceiba for and the plugins it wants (E11-4,
-- D71). An organization with no row was never asked.
CREATE TABLE plugin_choice (
    organization_id uuid        NOT NULL PRIMARY KEY REFERENCES organization (id),
    workspace_use   text        NOT NULL CHECK (workspace_use IN ('personal', 'team')),
    revision        bigint      NOT NULL CHECK (revision >= 1),
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL
);

-- One row per plugin chosen. The names are those of the catalogue in the
-- code, which grows without a migration.
CREATE TABLE chosen_plugin (
    organization_id uuid NOT NULL REFERENCES plugin_choice (organization_id),
    plugin          text NOT NULL,
    PRIMARY KEY (organization_id, plugin)
);
