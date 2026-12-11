-- Undoes 0032_local_account (E13-1, D63): the password hash is required
-- again. The server never creates a local account, so every row has one; if
-- one had none, this would fail and nothing would change.
ALTER TABLE account ALTER COLUMN password_hash SET NOT NULL;
