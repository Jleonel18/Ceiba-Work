-- Undoes 0038_github (E12-1, D74). The connections are lost, with their
-- tokens; their events stay in change_event.
DROP TABLE github_link;
DROP TABLE github_repository;
