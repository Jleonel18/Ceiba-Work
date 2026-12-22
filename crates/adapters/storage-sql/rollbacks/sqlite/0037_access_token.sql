-- Undoes 0037_access_token (E1-12, D73). The tokens are lost, so whatever
-- used one stops entering; their events stay in change_event.
DROP TABLE access_token;
