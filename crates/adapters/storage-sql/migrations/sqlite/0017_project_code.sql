-- Joining a project with its code (E3-5, D33).
--
-- code is the project's code: 12 symbols of the alphabet without the ones
-- people mix up (no I, O, 0 or 1), stored in capitals without the hyphens
-- (H4NP7WQC3MXE, shown as H4NP-7WQC-3MXE). It is unique in the whole
-- server. Existing projects get a random one; regenerating it replaces it.
ALTER TABLE project ADD COLUMN code TEXT NOT NULL DEFAULT '';
UPDATE project SET code =
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1) ||
    substr('ABCDEFGHJKLMNPQRSTUVWXYZ23456789', (abs(random()) % 32) + 1, 1);
CREATE UNIQUE INDEX project_code ON project (code);

-- Who an admin of a project removed from it (E3-1): its code does not let
-- them in again until an admin adds them (E3-5, D33). Whoever left on their
-- own, or was expelled from the organization, is not here.
CREATE TABLE project_removal (
    project_id TEXT NOT NULL REFERENCES project (id),
    account_id TEXT NOT NULL REFERENCES account (id),
    PRIMARY KEY (project_id, account_id)
) STRICT;
