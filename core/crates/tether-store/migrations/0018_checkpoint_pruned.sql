-- Schema 0018: mark checkpoint file blobs that retention has pruned.

ALTER TABLE checkpoint_files ADD COLUMN pruned INTEGER NOT NULL DEFAULT 0 CHECK (pruned IN (0, 1));
