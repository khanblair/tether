ALTER TABLE project_network RENAME TO project_network_old;

CREATE TABLE project_network (
    project_id TEXT PRIMARY KEY REFERENCES projects (id) ON DELETE CASCADE,
    allowed    INTEGER CHECK (allowed IN (0, 1)),
    updated_at INTEGER NOT NULL
) STRICT;

INSERT INTO project_network (project_id, allowed, updated_at)
SELECT project_id, allowed, updated_at FROM project_network_old;

DROP TABLE project_network_old;
