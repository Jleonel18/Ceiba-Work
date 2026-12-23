-- What each organization uses Ceiba for and the plugins it wants (E11-4,
-- D71). An organization with no row was never asked.
CREATE TABLE plugin_choice (
    organization_id TEXT    NOT NULL PRIMARY KEY REFERENCES organization (id),
    workspace_use   TEXT    NOT NULL CHECK (workspace_use IN ('personal', 'team')),
    revision        INTEGER NOT NULL CHECK (revision >= 1),
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL
) STRICT;

-- One row per plugin chosen. The names are those of the catalogue in the
-- code, which grows without a migration.
CREATE TABLE chosen_plugin (
    organization_id TEXT NOT NULL REFERENCES plugin_choice (organization_id),
    plugin          TEXT NOT NULL,
    PRIMARY KEY (organization_id, plugin)
) STRICT;
