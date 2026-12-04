-- Schema 0020: the rebuildable SQLite cache for vault notes and links.

CREATE TABLE vault_notes (
    vault_id         TEXT NOT NULL,
    path             TEXT NOT NULL,
    title            TEXT NOT NULL,
    frontmatter_json TEXT NOT NULL,
    headings_json    TEXT NOT NULL,
    tags             TEXT NOT NULL,
    mtime            INTEGER NOT NULL,
    size             INTEGER NOT NULL CHECK (size >= 0),
    content_hash     TEXT NOT NULL,
    indexed_at       INTEGER NOT NULL,
    PRIMARY KEY (vault_id, path)
) STRICT;

CREATE INDEX vault_notes_project_title
    ON vault_notes (vault_id, title);

CREATE TABLE vault_links (
    id             INTEGER PRIMARY KEY,
    vault_id       TEXT NOT NULL,
    source_path    TEXT NOT NULL,
    target         TEXT NOT NULL,
    kind           TEXT NOT NULL CHECK (kind IN ('wikilink', 'embed')),
    resolved_path  TEXT,
    line           INTEGER NOT NULL CHECK (line > 0)
) STRICT;

CREATE INDEX vault_links_source
    ON vault_links (vault_id, source_path);

CREATE INDEX vault_links_target
    ON vault_links (vault_id, target);

CREATE INDEX vault_links_backlinks
    ON vault_links (vault_id, resolved_path);
