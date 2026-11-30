-- The sprints whose closing the issues module recorded (E6-3, D56): the
-- reaction `issues.sprint-closed` inserts the row in the same transaction
-- that moves the unfinished issues of the sprint, and an edit that would put
-- an issue in a sprint recorded here is refused. Only identifiers of the
-- planning module, without foreign keys between modules, as `issue_writer`.
CREATE TABLE issue_closed_sprint (
    sprint_id  uuid        NOT NULL PRIMARY KEY,
    project_id uuid        NOT NULL,
    closed_at  timestamptz NOT NULL
);
