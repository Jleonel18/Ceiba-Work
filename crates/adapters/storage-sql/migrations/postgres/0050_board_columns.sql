-- The columns of the board (E5-5, D98): each one is a run of consecutive
-- statuses, so it has no identifier, only its place. It has a name only when
-- it holds several statuses.
CREATE TABLE board_column (
    project_id uuid   NOT NULL REFERENCES workflow (project_id),
    position   bigint NOT NULL CHECK (position >= 0),
    name       text   CHECK (name IS NULL OR length(name) >= 1),
    PRIMARY KEY (project_id, position)
);

-- The position of the column of each status.
ALTER TABLE status ADD COLUMN board_column bigint NOT NULL DEFAULT 0
    CHECK (board_column >= 0);

-- The projects that already existed get one column per status.
UPDATE status SET board_column = position;
INSERT INTO board_column (project_id, position)
SELECT project_id, position FROM status;

ALTER TABLE status ALTER COLUMN board_column DROP DEFAULT;
