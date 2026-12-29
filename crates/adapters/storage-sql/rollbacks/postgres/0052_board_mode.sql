-- Undoes 0052_board_mode (E5-3, D100): every project is left by sprints, the
-- only mode the release before knows. Which ones were continuous is lost.
UPDATE workflow SET board_mode = 'sprint' WHERE board_mode <> 'sprint';
ALTER TABLE workflow DROP CONSTRAINT workflow_board_mode_check;
ALTER TABLE workflow ADD CONSTRAINT workflow_board_mode_check
    CHECK (board_mode IN ('sprint'));
