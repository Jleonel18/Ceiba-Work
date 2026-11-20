-- Removing a status in three steps (E4-1, D42): the workflow marks the
-- status as retiring, the issues module decides once per mark, and the
-- status leaves the workflow or comes back to it.

-- The revision of the workflow saved with the status as retiring: the mark
-- of its removal. NULL when the status is not being removed.
ALTER TABLE status ADD COLUMN retiring_since INTEGER
    CHECK (retiring_since IS NULL OR retiring_since >= 1);

-- The decision of issues about a status, for the latest mark it saw:
-- retired = 1, no issue goes into it any more; retired = 0, it had issues
-- and stays in the workflow. The reservation, its lease and the barrier of
-- D41 are gone.
CREATE TABLE status_retirement_d42 (
    project_id    TEXT    NOT NULL,
    status_id     TEXT    NOT NULL,
    mark_revision INTEGER NOT NULL CHECK (mark_revision >= 0),
    retired       INTEGER NOT NULL CHECK (retired IN (0, 1)),
    PRIMARY KEY (project_id, status_id)
) STRICT;

-- A mark of D41 becomes «retired» with mark 0 when the status was removed
-- for good, or is no longer in the workflow even if its StatusRemoved was
-- never delivered. A status still in the workflow had only a reservation
-- that did not remove it: its row goes, and issues go into it again. The
-- server migrates when it starts, before serving any request (D42).
INSERT INTO status_retirement_d42 (project_id, status_id, mark_revision, retired)
SELECT r.project_id, r.status_id, 0, 1
FROM status_retirement r
WHERE r.retired = 1
   OR NOT EXISTS (SELECT 1 FROM status s WHERE s.id = r.status_id);

DROP TABLE status_retirement;
ALTER TABLE status_retirement_d42 RENAME TO status_retirement;
