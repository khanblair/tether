-- Schema 0030: restore FTS rowids after the message_parts rebuild.
DELETE FROM message_fts;

INSERT INTO message_fts (rowid, part_id, message_id, session_id, body)
SELECT p.rowid, p.id, m.id, m.session_id, json_extract(p.body_json, '$.text')
FROM message_parts p JOIN messages m ON m.id = p.message_id
WHERE p.kind = 'text' AND m.rewound = 0;
