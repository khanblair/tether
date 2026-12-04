-- Add the structured citation part for databases created before P1-09.
DROP TRIGGER message_fts_part_insert;
DROP TRIGGER message_fts_part_update;
DROP TRIGGER message_fts_part_delete;
DROP TRIGGER message_fts_rewind;
DROP TRIGGER message_fts_message_delete;

CREATE TABLE message_parts_new (
    id         TEXT PRIMARY KEY,
    message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    seq        INTEGER NOT NULL CHECK (seq >= 0),
    kind       TEXT NOT NULL CHECK (kind IN (
        'text', 'image_ref', 'citations', 'tool_call', 'tool_result', 'thinking', 'compaction_summary')),
    body_json  TEXT NOT NULL,
    UNIQUE (message_id, seq)
) STRICT;
INSERT INTO message_parts_new (id, message_id, seq, kind, body_json)
SELECT id, message_id, seq, kind, body_json FROM message_parts;
DROP TABLE message_parts;
ALTER TABLE message_parts_new RENAME TO message_parts;

CREATE TRIGGER message_fts_part_insert AFTER INSERT ON message_parts BEGIN
    INSERT INTO message_fts (rowid, part_id, message_id, session_id, body)
    SELECT NEW.rowid, NEW.id, m.id, m.session_id, json_extract(NEW.body_json, '$.text')
    FROM messages m WHERE m.id = NEW.message_id AND NEW.kind = 'text' AND m.rewound = 0;
END;
CREATE TRIGGER message_fts_part_update AFTER UPDATE ON message_parts BEGIN
    DELETE FROM message_fts WHERE rowid = OLD.rowid;
    INSERT INTO message_fts (rowid, part_id, message_id, session_id, body)
    SELECT NEW.rowid, NEW.id, m.id, m.session_id, json_extract(NEW.body_json, '$.text')
    FROM messages m WHERE m.id = NEW.message_id AND NEW.kind = 'text' AND m.rewound = 0;
END;
CREATE TRIGGER message_fts_part_delete AFTER DELETE ON message_parts BEGIN
    DELETE FROM message_fts WHERE rowid = OLD.rowid;
END;
CREATE TRIGGER message_fts_rewind AFTER UPDATE OF rewound ON messages BEGIN
    DELETE FROM message_fts WHERE rowid IN (SELECT rowid FROM message_parts WHERE message_id = NEW.id);
    INSERT INTO message_fts (rowid, part_id, message_id, session_id, body)
    SELECT p.rowid, p.id, NEW.id, NEW.session_id, json_extract(p.body_json, '$.text')
    FROM message_parts p WHERE p.message_id = NEW.id AND p.kind = 'text' AND NEW.rewound = 0;
END;
CREATE TRIGGER message_fts_message_delete BEFORE DELETE ON messages BEGIN
    DELETE FROM message_fts WHERE rowid IN (SELECT rowid FROM message_parts WHERE message_id = OLD.id);
END;
