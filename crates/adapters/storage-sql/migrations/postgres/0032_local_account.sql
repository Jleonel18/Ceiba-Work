-- The local account of local mode (E13-1, D63) has no password: the hash
-- becomes optional, so the schema is the same on both engines. The server
-- never creates a local account.
ALTER TABLE account ALTER COLUMN password_hash DROP NOT NULL;
