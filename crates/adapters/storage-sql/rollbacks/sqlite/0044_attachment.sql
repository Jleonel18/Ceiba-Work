-- Undoes 0044_attachment (E4-6, D82). The files are lost, and so are the
-- notifications that tell of them: the release before does not know that
-- reason and could not read the bell. Their events stay in change_event,
-- which that release never reads.
DELETE FROM notification WHERE reason = 'attached';
DROP TABLE attachment_content;
DROP TABLE attachment;
