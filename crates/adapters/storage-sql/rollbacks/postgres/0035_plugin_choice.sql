-- Undoes 0035_plugin_choice (E11-4, D71). What each organization chose is
-- lost; its events stay in change_event.
DROP TABLE chosen_plugin;
DROP TABLE plugin_choice;
