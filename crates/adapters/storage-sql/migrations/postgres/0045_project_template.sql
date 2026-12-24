-- Projects from the Kanban and bug tracking templates (E2-7, D83).
ALTER TABLE project DROP CONSTRAINT project_template_check;
ALTER TABLE project ADD CONSTRAINT project_template_check
    CHECK (template IN ('scrum', 'kanban', 'bugs'));
