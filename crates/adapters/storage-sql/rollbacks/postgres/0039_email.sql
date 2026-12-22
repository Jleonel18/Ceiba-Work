-- Undoes 0039_email (E15, D75). What each person prefers is lost, and what
-- waited to be sent is not sent; the notifications stay in the bell.
DROP TABLE email_preference;
DROP INDEX notification_relay_at;
ALTER TABLE notification DROP COLUMN relay_at;
