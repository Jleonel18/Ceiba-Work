-- Undoes 0042_project_plugin_off (E11-3, D80). What each project turned off
-- is lost: the release before uses in every project the plugins that the
-- organization chose.
DROP TABLE project_plugin_off;
