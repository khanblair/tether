CREATE TABLE connector_links (
    connector TEXT NOT NULL,
    chat_id TEXT NOT NULL,
    label TEXT NOT NULL,
    paired_at_ms INTEGER NOT NULL,
    last_seen_ms INTEGER,
    PRIMARY KEY (connector, chat_id)
) STRICT;
