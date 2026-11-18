-- Joining a project with its code (E3-5, D33).
--
-- code is the project's code: 12 symbols of the alphabet without the ones
-- people mix up (no I, O, 0 or 1), stored in capitals without the hyphens
-- (H4NP7WQC3MXE, shown as H4NP-7WQC-3MXE). It is unique in the whole
-- server. Existing projects get a random one; regenerating it replaces it.
ALTER TABLE project ADD COLUMN code text;
UPDATE project SET code = (
    SELECT string_agg(
        substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', 1 + floor(random() * 32)::int, 1), ''
    )
    -- Referencing the row makes the subquery run once per project.
    FROM generate_series(1, 12 + 0 * length(project.key))
);
ALTER TABLE project ALTER COLUMN code SET NOT NULL;
ALTER TABLE project ADD CONSTRAINT project_code_length CHECK (length(code) = 12);
CREATE UNIQUE INDEX project_code ON project (code);

-- Who an admin of a project removed from it (E3-1): its code does not let
-- them in again until an admin adds them (E3-5, D33). Whoever left on their
-- own, or was expelled from the organization, is not here.
CREATE TABLE project_removal (
    project_id uuid NOT NULL REFERENCES project (id),
    account_id uuid NOT NULL REFERENCES account (id),
    PRIMARY KEY (project_id, account_id)
);
