-- The plugins each project turned off (E11-3, D80); without a row, it uses
-- those its organization chose. The names are those of the catalogue in the
-- code, which grows without a migration. The rows go with the project.
CREATE TABLE project_plugin_off (
    project_id TEXT NOT NULL REFERENCES project (id) ON DELETE CASCADE,
    plugin     TEXT NOT NULL,
    PRIMARY KEY (project_id, plugin)
) STRICT;
