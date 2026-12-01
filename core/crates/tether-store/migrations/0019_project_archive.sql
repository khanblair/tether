-- Schema 0019: saved project archive metadata.

ALTER TABLE projects ADD COLUMN archived_at INTEGER;
ALTER TABLE projects ADD COLUMN archive_name TEXT;
ALTER TABLE projects ADD COLUMN archive_sha256 TEXT;
ALTER TABLE projects ADD COLUMN archive_bytes INTEGER;
