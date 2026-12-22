-- Undoes 0036_notification (E9-1, D72). The notifications are lost; the
-- events they told stay in change_event.
DROP TABLE notification;
DELETE FROM event_delivery WHERE subscriber = 'notifications.issues';
DELETE FROM event_failure WHERE subscriber = 'notifications.issues';
