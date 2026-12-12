-- Schema 0029: remember whether a session last used Bypass.
ALTER TABLE sessions ADD COLUMN bypass INTEGER NOT NULL DEFAULT 0
    CHECK (bypass IN (0, 1));
