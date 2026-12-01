-- Undoes 0031_issue_closed_sprint (E6-3, D56). The issues moved when their
-- sprint was closed stay where they went. The deliveries of `SprintClosed`
-- to `issues.sprint-closed` are kept on purpose: delivering an old closing
-- again would move issues that were reopened since, maybe to a sprint that
-- is closed by now. Without the rows, an edit is still refused a closed
-- sprint by the question to planning (D55), only without closing the margin
-- of D56 for the sprints closed before the migration is applied again.
DROP TABLE issue_closed_sprint;
