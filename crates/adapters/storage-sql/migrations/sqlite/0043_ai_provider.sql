-- Which provider the key of each organization is of (E14-8, D81). Until now
-- there was only one.
ALTER TABLE ai_connection ADD COLUMN provider TEXT NOT NULL DEFAULT 'claude'
    CHECK (provider IN ('claude', 'openai', 'gemini', 'deepseek'));
