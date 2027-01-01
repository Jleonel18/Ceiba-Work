-- Undoes 0054_member_departure (E18-9, D109). The release before only knows of
-- expelled members, so whoever had left stays out as one: their Owner or an
-- Admin readmits them. Without this they would be back inside.
UPDATE organization_member SET expelled_at = left_at, left_at = NULL
WHERE left_at IS NOT NULL;
ALTER TABLE organization_member DROP COLUMN left_at;
