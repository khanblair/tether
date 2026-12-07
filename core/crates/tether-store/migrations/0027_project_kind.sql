-- Schema 0027: project kind. A `chat` row is the hidden chat workspace that holds every chat.
-- Existing rows stay projects. The partial unique index allows at most one chat workspace.
ALTER TABLE projects ADD COLUMN kind TEXT NOT NULL DEFAULT 'project' CHECK (kind IN ('project', 'chat'));
CREATE UNIQUE INDEX projects_one_chat ON projects (kind) WHERE kind = 'chat';
