-- What each person is told in the bell (E9-1, D72): one row per person and
-- event. The names are those of the moment. The project and the issue
-- belong to other modules, so they are not references.
CREATE TABLE notification (
    id              uuid        NOT NULL PRIMARY KEY,
    recipient_id    uuid        NOT NULL REFERENCES account (id),
    event_id        uuid        NOT NULL REFERENCES change_event (id),
    organization_id uuid        NOT NULL REFERENCES organization (id),
    project_id      uuid        NOT NULL,
    issue_id        uuid        NOT NULL,
    issue_number    bigint      NOT NULL,
    issue_title     text        NOT NULL,
    actor_name      text        NOT NULL,
    reason          text        NOT NULL,
    -- Only when the reason is a change of status.
    status_name     text       ,
    occurred_at     timestamptz NOT NULL,
    read_at         timestamptz,
    UNIQUE (recipient_id, event_id)
);

-- The bell: the latest of a person.
CREATE INDEX notification_recipient_occurred_at
    ON notification (recipient_id, organization_id, occurred_at, id);

-- Those of an issue that is deleted.
CREATE INDEX notification_issue ON notification (issue_id);

-- What happened before there was a bell is told to nobody: without this, the
-- subscriber would receive the whole log.
INSERT INTO event_delivery (subscriber, event_id, delivered_at)
SELECT 'notifications.issues', id, occurred_at
FROM change_event
WHERE kind IN ('IssueCreated', 'IssueFieldChanged', 'IssueTransitioned', 'CommentAdded', 'IssueDeleted');
