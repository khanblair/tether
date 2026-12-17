//! JSON schemas for the artifact tools.

use serde_json::{Value, json};

use super::{MAX_BODY_BYTES, MAX_LANGUAGE_CHARS, MAX_NOTE_CHARS, MAX_TITLE_CHARS};

pub(super) fn create_schema() -> Value {
    json!({
        "type":"object",
        "properties": {
            "title":{"type":"string","minLength":1,"maxLength":MAX_TITLE_CHARS},
            "format":{"type":"string","enum":["document","slides","webpage","image","code","table"]},
            "language":{"type":"string","maxLength":MAX_LANGUAGE_CHARS},
            "content":{"type":"string","maxLength":MAX_BODY_BYTES}
        },
        "required":["title","format","content"],
        "additionalProperties":false
    })
}

pub(super) fn update_schema() -> Value {
    json!({
        "type":"object",
        "properties": {
            "id":{"type":"string","minLength":1},
            "content":{"type":"string","maxLength":MAX_BODY_BYTES},
            "expected_version":{"type":"integer","minimum":1},
            "note":{"type":"string","maxLength":MAX_NOTE_CHARS}
        },
        "required":["id","content","expected_version"],
        "additionalProperties":false
    })
}

pub(super) fn read_schema() -> Value {
    json!({
        "type":"object",
        "properties":{
            "id":{"type":"string","minLength":1},
            "offset":{"type":"integer","minimum":0,"default":0},
            "limit":{"type":"integer","minimum":1,"maximum":65536,"default":65536}
        },
        "required":["id"],
        "additionalProperties":false
    })
}
