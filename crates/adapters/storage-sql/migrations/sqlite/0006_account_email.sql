-- Email of an account (D8): every new account has one, so it is required by
-- the domain; accounts created before it was required have none, hence NULL.
-- Stored trimmed and in lowercase, and unique (NULLs do not clash).
ALTER TABLE account ADD COLUMN email TEXT;
CREATE UNIQUE INDEX account_email ON account (email);
