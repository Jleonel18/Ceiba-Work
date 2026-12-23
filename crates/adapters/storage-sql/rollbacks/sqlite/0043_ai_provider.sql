-- Undoes 0043_ai_provider (E14-8, D81). The connections with another provider
-- are lost, with their keys: the release before would show them to Claude.
DELETE FROM ai_connection WHERE provider <> 'claude';
ALTER TABLE ai_connection DROP COLUMN provider;
