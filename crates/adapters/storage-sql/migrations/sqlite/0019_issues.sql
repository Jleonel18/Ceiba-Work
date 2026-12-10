-- The issues of each project, the counter that numbers them and the marks
-- of the statuses being removed from the workflow (E4-1, D40, D41). They
-- belong to the issues module, which refers to projects, organizations,
-- statuses and accounts only by their identifiers: no foreign keys to the
-- tables of other modules. The parent is an issue of the same module.
--
-- Instants are text in UTC: 2026-11-10T15:00:00.000Z. Only the columns of
-- E4-1: the assignee, priority, points, sprint and dates come with E4-2.

-- The next number of each project. Created with the first issue, or with
-- the first reservation of one of its statuses, which only locks it; it only
-- grows, so a number is never given twice (D40).
CREATE TABLE issue_counter (
    project_id  TEXT    NOT NULL PRIMARY KEY,
    next_number INTEGER NOT NULL CHECK (next_number >= 1)
) STRICT;

-- The key (PC-1) is the key of the project and the number, made when read.
CREATE TABLE issue (
    id              TEXT    NOT NULL PRIMARY KEY,
    project_id      TEXT    NOT NULL,
    organization_id TEXT    NOT NULL,
    number          INTEGER NOT NULL CHECK (number >= 1),
    type            TEXT    NOT NULL
        CHECK (type IN ('epic', 'story', 'task', 'bug', 'subtask')),
    title           TEXT    NOT NULL CHECK (length(title) BETWEEN 1 AND 255),
    -- Markdown, as it was written; NULL when there is none.
    description     TEXT,
    status_id       TEXT    NOT NULL,
    parent_id       TEXT    REFERENCES issue (id),
    reporter_id     TEXT    NOT NULL,
    revision        INTEGER NOT NULL CHECK (revision >= 1),
    created_at      TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL,
    UNIQUE (project_id, number)
) STRICT;

-- Counting the issues of a status before removing it (D41).
CREATE INDEX issue_project_status ON issue (project_id, status_id);

-- The mark of a status being removed, or removed (D41). Never deleted:
-- reservation_id and reserved_until hold the reservation under way, if
-- any; a creation that read the workflow before stale_before, or before the
-- end of the reservation, is refused; retired = 1 refuses every creation.
CREATE TABLE status_retirement (
    project_id     TEXT    NOT NULL,
    status_id      TEXT    NOT NULL,
    reservation_id TEXT,
    reserved_until TEXT,
    stale_before   TEXT,
    retired        INTEGER NOT NULL CHECK (retired IN (0, 1)),
    PRIMARY KEY (project_id, status_id),
    CHECK ((reservation_id IS NULL) = (reserved_until IS NULL))
) STRICT;

-- The counter belongs to issues now (D40): projects no longer numbers them.
ALTER TABLE project DROP COLUMN next_issue_number;
