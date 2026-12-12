-- Schema 0028: distinguish user-created sessions from scheduled-run sessions.
ALTER TABLE sessions ADD COLUMN origin TEXT NOT NULL DEFAULT 'user'
    CHECK (origin IN ('user', 'schedule'));
