-- The board of a project is worked by sprints or is continuous (E5-3, D100).
ALTER TABLE workflow DROP CONSTRAINT workflow_board_mode_check;
ALTER TABLE workflow ADD CONSTRAINT workflow_board_mode_check
    CHECK (board_mode IN ('sprint', 'kanban'));
