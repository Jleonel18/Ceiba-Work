-- The issues of each project, the counter that numbers them and the marks
-- of the statuses being removed from the workflow (E4-1, D40, D41). They
-- belong to the issues module, which refers to projects, organizations,
-- statuses and accounts only by their identifiers: no foreign keys to the
-- tables of other modules. The parent is an issue of the same module.
--
-- Only the columns of E4-1: the assignee, priority, points, sprint and dates
-- come with E4-2.

-- The next number of each project. Created with the first issue, or with
-- the first reservation of one of its statuses, which only locks it; it only
-- grows, so a number is never given twice (D40). Its row is the lock that
-- serializes creating issues and reserving statuses of a project (D41).
CREATE TABLE issue_counter (
    project_id  uuid   NOT NULL PRIMARY KEY,
    next_number bigint NOT NULL CHECK (next_number >= 1)
);

-- The key (PC-1) is the key of the project and the number, made when read.
CREATE TABLE issue (
    id              uuid        NOT NULL PRIMARY KEY,
    project_id      uuid        NOT NULL,
    organization_id uuid        NOT NULL,
    number          bigint      NOT NULL CHECK (number >= 1),
    type            text        NOT NULL
        CHECK (type IN ('epic', 'story', 'task', 'bug', 'subtask')),
    title           text        NOT NULL CHECK (length(title) BETWEEN 1 AND 255),
    -- Markdown, as it was written; NULL when there is none.
    description     text,
    status_id       uuid        NOT NULL,
    parent_id       uuid        REFERENCES issue (id),
    reporter_id     uuid        NOT NULL,
    revision        bigint      NOT NULL CHECK (revision >= 1),
    created_at      timestamptz NOT NULL,
    updated_at      timestamptz NOT NULL,
    UNIQUE (project_id, number)
);

-- Counting the issues of a status before removing it (D41).
CREATE INDEX issue_project_status ON issue (project_id, status_id);

-- The mark of a status being removed, or removed (D41). Never deleted:
-- reservation_id and reserved_until hold the reservation under way, if
-- any; a creation that read the workflow before stale_before, or before the
-- end of the reservation, is refused; retired refuses every creation.
CREATE TABLE status_retirement (
    project_id     uuid        NOT NULL,
    status_id      uuid        NOT NULL,
    reservation_id uuid,
    reserved_until timestamptz,
    stale_before   timestamptz,
    retired        boolean     NOT NULL,
    PRIMARY KEY (project_id, status_id),
    CHECK ((reservation_id IS NULL) = (reserved_until IS NULL))
);

-- The counter belongs to issues now (D40): projects no longer numbers them.
ALTER TABLE project DROP COLUMN next_issue_number;
