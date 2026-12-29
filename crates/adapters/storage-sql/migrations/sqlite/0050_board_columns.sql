-- The columns of the board (E5-5, D98): each one is a run of consecutive
-- statuses, so it has no identifier, only its place. It has a name only when
-- it holds several statuses.
CREATE TABLE board_column (
    project_id TEXT    NOT NULL REFERENCES workflow (project_id),
    position   INTEGER NOT NULL CHECK (position >= 0),
    name       TEXT    CHECK (name IS NULL OR length(name) >= 1),
    PRIMARY KEY (project_id, position)
) STRICT;

-- The position of the column of each status. SQLite only adds a NOT NULL
-- column with a default; every save writes it.
ALTER TABLE status ADD COLUMN board_column INTEGER NOT NULL DEFAULT 0
    CHECK (board_column >= 0);

-- The projects that already existed get one column per status.
UPDATE status SET board_column = position;
INSERT INTO board_column (project_id, position)
SELECT project_id, position FROM status;
