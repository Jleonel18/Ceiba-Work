-- Undoes 0024_issue_comments (D49), so that the release before it opens the
-- database again without restoring a copy. That release does not know of
-- comments, so they go for good. The CommentAdded events stay in
-- change_event: the history is append-only, and the release before E4-4
-- never reads them.

DROP TABLE comment;
