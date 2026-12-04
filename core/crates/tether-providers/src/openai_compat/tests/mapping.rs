//! Stream mapping tests.

use tether_types::ToolCallId;

use crate::openai_compat::stream::StreamState;
use crate::sse::SseParser;
use crate::transport::StreamMapper;
use crate::{ProviderError, ResponseUsage, StopReason, StreamEvent};

const ROOT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/provider-streams/"
);

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{ROOT}{name}")).unwrap()
}

fn run(input: &str) -> (Vec<StreamEvent>, Result<(), ProviderError>) {
    run_with(input, crate::Dialect::Plain)
}

fn run_with(input: &str, dialect: crate::Dialect) -> (Vec<StreamEvent>, Result<(), ProviderError>) {
    let mut state = StreamState::new(dialect);
    let mut events = Vec::new();
    for sse in SseParser::new().push(input.as_bytes()) {
        match state.handle(&sse) {
            Ok(mapped) => events.extend(mapped),
            Err(error) => return (events, Err(error)),
        }
    }
    (events, state.finish())
}

#[test]
fn deepseek_text_is_exact() {
    let (events, result) = run(&fixture("deepseek-text.sse"));
    assert_eq!(result, Ok(()));
    assert_eq!(
        events,
        vec![
            StreamEvent::TextDelta {
                text: "Hello".to_owned()
            },
            StreamEvent::TextDelta {
                text: " world".to_owned()
            },
            StreamEvent::Usage(ResponseUsage {
                input_tokens: 12,
                output_tokens: 4,
                ..ResponseUsage::default()
            }),
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            }
        ]
    );
}

#[test]
fn reasoning_and_usage_are_exact() {
    let (events, result) = run_with(&fixture("deepseek-reasoning.sse"), crate::Dialect::DeepSeek);
    assert_eq!(result, Ok(()));
    assert_eq!(
        events,
        vec![
            StreamEvent::ThinkingDelta {
                text: "Plan".to_owned()
            },
            StreamEvent::TextDelta {
                text: "Answer".to_owned()
            },
            StreamEvent::Usage(ResponseUsage {
                input_tokens: 6,
                output_tokens: 3,
                cache_read_tokens: 2,
                ..ResponseUsage::default()
            }),
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            }
        ]
    );
    let (events, result) = run(&fixture("openrouter-reasoning.sse"));
    assert_eq!(result, Ok(()));
    assert_eq!(
        events,
        vec![
            StreamEvent::ThinkingDelta {
                text: "Think".to_owned()
            },
            StreamEvent::TextDelta {
                text: "Answer".to_owned()
            },
            StreamEvent::Usage(ResponseUsage {
                input_tokens: 8,
                output_tokens: 3,
                ..ResponseUsage::default()
            }),
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            }
        ]
    );
}

#[test]
fn tool_call_and_stop_reason_are_exact() {
    let (events, result) = run(&fixture("deepseek-tool-call.sse"));
    let id = ToolCallId::new("call_ds");
    assert_eq!(result, Ok(()));
    assert_eq!(
        events,
        vec![
            StreamEvent::ToolCallStarted {
                id: id.clone(),
                name: "read_file".to_owned()
            },
            StreamEvent::ToolCallArgsDelta {
                id: id.clone(),
                json_fragment: "{\"p".to_owned()
            },
            StreamEvent::ToolCallArgsDelta {
                id: id.clone(),
                json_fragment: "ath\":\"src/".to_owned()
            },
            StreamEvent::ToolCallArgsDelta {
                id: id.clone(),
                json_fragment: "main.rs\"}".to_owned()
            },
            StreamEvent::ToolCallFinished { id },
            StreamEvent::Usage(ResponseUsage {
                input_tokens: 20,
                output_tokens: 8,
                ..ResponseUsage::default()
            }),
            StreamEvent::Finished {
                stop_reason: StopReason::ToolUse
            }
        ]
    );
    let (events, result) = run(&fixture("deepseek-length.sse"));
    assert_eq!(result, Ok(()));
    assert_eq!(
        events,
        vec![
            StreamEvent::TextDelta {
                text: "cut".to_owned()
            },
            StreamEvent::Finished {
                stop_reason: StopReason::MaxTokens
            }
        ]
    );
}

#[test]
fn comments_cache_error_and_truncation_are_exact() {
    let (events, result) = run(&fixture("openrouter-text.sse"));
    assert_eq!(result, Ok(()));
    assert_eq!(
        events,
        vec![
            StreamEvent::TextDelta {
                text: "Hello".to_owned()
            },
            StreamEvent::Usage(ResponseUsage {
                input_tokens: 9,
                output_tokens: 4,
                cache_read_tokens: 3,
                ..ResponseUsage::default()
            }),
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            }
        ]
    );
    let (events, result) = run(&fixture("openrouter-error.sse"));
    assert_eq!(
        events,
        vec![StreamEvent::TextDelta {
            text: "Partial".to_owned()
        }]
    );
    assert_eq!(
        result,
        Err(ProviderError::Auth {
            message: "credits are required".to_owned()
        })
    );
    let (events, result) = run(&fixture("openai-compat-truncated.sse"));
    assert_eq!(
        events,
        vec![StreamEvent::TextDelta {
            text: "Cut off".to_owned()
        }]
    );
    assert_eq!(
        result,
        Err(ProviderError::MalformedStream {
            message: "the stream ended before [DONE]".to_owned()
        })
    );
}

#[test]
fn two_indexes_finish_in_order_and_empty_fragments_are_ignored() {
    let input = concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":2,\"id\":\"two\",\"function\":{\"name\":\"b\",\"arguments\":\"\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"one\",\"function\":{\"name\":\"a\",\"arguments\":\"{}\"}}]},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n",
    );
    let (events, result) = run(input);
    assert_eq!(result, Ok(()));
    assert_eq!(
        events,
        vec![
            StreamEvent::ToolCallStarted {
                id: ToolCallId::new("two"),
                name: "b".to_owned()
            },
            StreamEvent::ToolCallStarted {
                id: ToolCallId::new("one"),
                name: "a".to_owned()
            },
            StreamEvent::ToolCallArgsDelta {
                id: ToolCallId::new("one"),
                json_fragment: "{}".to_owned()
            },
            StreamEvent::ToolCallFinished {
                id: ToolCallId::new("one")
            },
            StreamEvent::ToolCallFinished {
                id: ToolCallId::new("two")
            },
            StreamEvent::Finished {
                stop_reason: StopReason::ToolUse
            }
        ]
    );
}

#[test]
fn a_call_without_an_id_gets_a_prefix_that_differs_per_response() {
    let sse = concat!(
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,",
        "\"function\":{\"name\":\"read_file\",\"arguments\":\"{}\"}}]}}]}\n\n",
    );
    let started = |input: &str| match run(input).0.first() {
        Some(StreamEvent::ToolCallStarted { id, .. }) => id.clone(),
        other => panic!("unexpected {other:?}"),
    };
    let first = started(sse);
    let second = started(sse);
    assert_ne!(first, second);
    assert!(first.as_str().starts_with("compat_") && first.as_str().ends_with("_0"));
}

#[test]
fn an_error_chunk_with_code_429_is_rate_limited() {
    let sse = "data: {\"error\":{\"code\":429,\"message\":\"slow down\"}}\n\n";
    assert_eq!(
        run(sse).1,
        Err(ProviderError::RateLimited {
            message: "slow down".to_owned(),
            retry_after_secs: None
        })
    );
}

#[test]
fn empty_text_deltas_are_ignored() {
    let sse = concat!(
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n",
    );
    assert_eq!(
        run(sse).0,
        vec![StreamEvent::Finished {
            stop_reason: StopReason::EndTurn
        }]
    );
}

#[test]
fn openrouter_cache_writes_are_reported_exactly() {
    let input = concat!(
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":20,\"completion_tokens\":4,\"prompt_tokens_details\":{\"cached_tokens\":6,\"cache_write_tokens\":5}}}\n\n",
        "data: [DONE]\n\n",
    );
    assert_eq!(
        run_with(input, crate::Dialect::OpenRouter).0,
        vec![
            StreamEvent::Usage(ResponseUsage {
                input_tokens: 9,
                output_tokens: 4,
                cache_read_tokens: 6,
                cache_write_tokens: 5,
            }),
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            }
        ]
    );
}

#[test]
fn cache_reads_and_writes_saturate_input_tokens() {
    let input = concat!(
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":1,\"prompt_tokens_details\":{\"cached_tokens\":2,\"cache_write_tokens\":4}}}\n\n",
        "data: [DONE]\n\n",
    );
    assert_eq!(
        run(input).0,
        vec![
            StreamEvent::Usage(ResponseUsage {
                input_tokens: 0,
                output_tokens: 1,
                cache_read_tokens: 2,
                cache_write_tokens: 4,
            }),
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            }
        ]
    );
}

#[test]
fn refusal_only_delta_is_forwarded() {
    let input = "data: {\"choices\":[{\"delta\":{\"refusal\":\"No\"}}]}\n\ndata: [DONE]\n\n";
    assert_eq!(
        run(input).0,
        vec![
            StreamEvent::TextDelta {
                text: "No".to_owned()
            },
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            }
        ]
    );
}

#[test]
fn openrouter_search_annotations_emit_citations_not_client_tool_calls() {
    let input = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Grounded\",\"annotations\":[{\"type\":\"url_citation\",\"url_citation\":{\"title\":\"Rust\",\"url\":\"https://www.rust-lang.org\"}}]}}]}\n\n",
        "data: [DONE]\n\n",
    );
    let events = run_with(input, crate::Dialect::OpenRouter).0;
    assert!(events.contains(&StreamEvent::Citations {
        urls: vec![crate::Citation {
            title: "Rust".to_owned(),
            url: "https://www.rust-lang.org".to_owned(),
        }]
    }));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, StreamEvent::ToolCallStarted { .. }))
    );
    assert_eq!(
        events.last(),
        Some(&StreamEvent::Finished {
            stop_reason: StopReason::EndTurn
        })
    );
}

#[test]
fn flat_and_null_annotations_are_accepted() {
    let input = concat!(
        "data: {\"choices\":[{\"delta\":{\"annotations\":[{\"url\":\"https://example.com\",\"title\":\"Example\"}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"annotations\":null}}]}\n\n",
        "data: [DONE]\n\n",
    );
    let events = run(input).0;
    assert!(events.contains(&StreamEvent::Citations {
        urls: vec![crate::Citation {
            title: "Example".to_owned(),
            url: "https://example.com".to_owned(),
        }]
    }));
    assert!(matches!(events.last(), Some(StreamEvent::Finished { .. })));
}

#[test]
fn null_and_empty_refusal_deltas_are_ignored() {
    let input = concat!(
        "data: {\"choices\":[{\"delta\":{\"refusal\":null}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"refusal\":\"\"}}]}\n\n",
        "data: [DONE]\n\n",
    );
    assert_eq!(
        run(input).0,
        vec![StreamEvent::Finished {
            stop_reason: StopReason::EndTurn
        }]
    );
}

#[test]
fn content_precedes_refusal_in_the_same_delta() {
    let input = "data: {\"choices\":[{\"delta\":{\"content\":\"Answer\",\"refusal\":\"No\"}}]}\n\ndata: [DONE]\n\n";
    assert_eq!(
        run(input).0,
        vec![
            StreamEvent::TextDelta {
                text: "Answer".to_owned()
            },
            StreamEvent::TextDelta {
                text: "No".to_owned()
            },
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            },
        ]
    );
}

fn usage_of(sse: &str) -> Option<ResponseUsage> {
    run(sse).0.into_iter().find_map(|event| match event {
        StreamEvent::Usage(usage) => Some(usage),
        _ => None,
    })
}

#[test]
fn null_prompt_token_details_count_as_no_cached_tokens() {
    let sse = "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":2,\"prompt_tokens_details\":null}}\n\ndata: [DONE]\n\n";
    assert_eq!(
        usage_of(sse),
        Some(ResponseUsage {
            input_tokens: 10,
            output_tokens: 2,
            cache_read_tokens: 0,
            cache_write_tokens: 0
        })
    );
    assert_eq!(run(sse).1, Ok(()));
}

#[test]
fn null_token_counts_count_as_zero() {
    let sse = "data: {\"usage\":{\"prompt_tokens\":null,\"completion_tokens\":3,\"prompt_tokens_details\":{\"cached_tokens\":null,\"cache_write_tokens\":null},\"prompt_cache_hit_tokens\":null}}\n\n";
    assert_eq!(
        usage_of(sse),
        Some(ResponseUsage {
            input_tokens: 0,
            output_tokens: 3,
            cache_read_tokens: 0,
            cache_write_tokens: 0
        })
    );
}

#[test]
fn null_tool_calls_and_null_choices_are_ignored() {
    let sse = concat!(
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hi\",\"tool_calls\":null}}]}\n\n",
        "data: {\"choices\":null}\n\n",
        "data: [DONE]\n\n",
    );
    assert_eq!(
        run(sse).0,
        vec![
            StreamEvent::TextDelta { text: "Hi".into() },
            StreamEvent::Finished {
                stop_reason: StopReason::EndTurn
            },
        ]
    );
}

#[test]
fn a_null_delta_and_a_null_function_do_not_break_the_chunk() {
    let sse = concat!(
        "data: {\"choices\":[{\"index\":0,\"delta\":null,\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n",
    );
    assert_eq!(
        run(sse).0,
        vec![StreamEvent::Finished {
            stop_reason: StopReason::EndTurn
        }]
    );
    let call = "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":null}]}}]}\n\n";
    assert_eq!(
        run(call).0,
        vec![StreamEvent::ToolCallStarted {
            id: ToolCallId::new("c1"),
            name: String::new()
        }]
    );
}
