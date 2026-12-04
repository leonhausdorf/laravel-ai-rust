//! The Vercel AI SDK's [UI message stream protocol](https://ai-sdk.dev/docs/ai-sdk-ui/stream-protocol):
//! one assistant message, made of a step for each request the run sent.

use std::collections::HashSet;

use serde_json::{Value, json};

use super::{Protocol, StreamEvent};
use crate::response::FinishReason;
use crate::usage::Usage;

pub(super) struct Vercel {
    message_id: String,
    started: bool,
    errored: bool,
    tool_calls: HashSet<String>,
    reason: Option<FinishReason>,
    usage: Usage,
}

impl Vercel {
    pub(super) fn new(message_id: String) -> Self {
        Self {
            message_id,
            started: false,
            errored: false,
            tool_calls: HashSet::new(),
            reason: None,
            usage: Usage::default(),
        }
    }

    fn started(&mut self, part: Value) -> Vec<Value> {
        if self.started {
            return vec![part];
        }

        self.started = true;

        vec![
            json!({ "type": "start", "messageId": self.message_id }),
            json!({ "type": "start-step" }),
            part,
        ]
    }

    fn map(&mut self, event: StreamEvent) -> Option<Value> {
        let part = match event {
            StreamEvent::TextStart { message_id } => {
                json!({ "type": "text-start", "id": message_id })
            }
            StreamEvent::TextDelta { message_id, delta } => {
                json!({ "type": "text-delta", "id": message_id, "delta": delta })
            }
            StreamEvent::TextEnd { message_id } => json!({ "type": "text-end", "id": message_id }),
            StreamEvent::ReasoningStart { reasoning_id } => {
                json!({ "type": "reasoning-start", "id": reasoning_id })
            }
            StreamEvent::ReasoningDelta {
                reasoning_id,
                delta,
            } => {
                json!({ "type": "reasoning-delta", "id": reasoning_id, "delta": delta })
            }
            StreamEvent::ReasoningEnd { reasoning_id } => {
                json!({ "type": "reasoning-end", "id": reasoning_id })
            }
            StreamEvent::ToolInputStart { tool_id, tool_name } => {
                json!({ "type": "tool-input-start", "toolCallId": tool_id, "toolName": tool_name })
            }
            StreamEvent::ToolInputDelta { tool_id, delta } => {
                json!({ "type": "tool-input-delta", "toolCallId": tool_id, "inputTextDelta": delta })
            }
            StreamEvent::ToolInputError {
                tool_id,
                tool_name,
                input,
                error,
            } => json!({
                "type": "tool-input-error",
                "toolCallId": tool_id,
                "toolName": tool_name,
                "input": input,
                "errorText": error,
            }),
            StreamEvent::ToolCall(call) => {
                self.tool_calls.insert(call.id.clone());

                json!({
                    "type": "tool-input-available",
                    "toolCallId": call.id,
                    "toolName": call.name,
                    "input": if call.arguments.is_null() { json!({}) } else { call.arguments },
                })
            }
            StreamEvent::ToolResult(result) => {
                // A result needs the call it answers in the same message...
                if !self.tool_calls.contains(&result.id) {
                    return None;
                }

                if result.failed {
                    json!({ "type": "tool-output-error", "toolCallId": result.id, "errorText": result.result })
                } else {
                    json!({ "type": "tool-output-available", "toolCallId": result.id, "output": result.result })
                }
            }
            StreamEvent::Citation { citation, .. } => {
                let mut part =
                    json!({ "type": "source-url", "sourceId": citation.url, "url": citation.url });
                if let Some(title) = citation.title {
                    part["title"] = json!(title);
                }
                part
            }
            StreamEvent::ProviderTool {
                provider,
                item_id,
                kind,
                status,
                data,
            } => {
                let mut metadata = serde_json::Map::new();
                metadata.insert(
                    provider.clone(),
                    json!({ "itemId": item_id, "status": status, "data": data }),
                );

                json!({ "type": "custom", "kind": format!("{provider}.{kind}"), "providerMetadata": metadata })
            }
            StreamEvent::Error { message, .. } => json!({ "type": "error", "errorText": message }),
            StreamEvent::StreamStart { .. } | StreamEvent::StreamEnd { .. } => return None,
        };

        Some(part)
    }
}

impl Protocol for Vercel {
    fn event(&mut self, event: StreamEvent) -> Vec<Value> {
        match &event {
            // One start for the message, then a step for each request the run sent...
            StreamEvent::StreamStart { .. } if self.started => {
                return vec![
                    json!({ "type": "finish-step" }),
                    json!({ "type": "start-step" }),
                ];
            }
            StreamEvent::StreamEnd { reason, usage } => {
                self.reason = Some(*reason);
                self.usage += *usage;

                return Vec::new();
            }
            StreamEvent::Error { .. } => self.errored = true,
            _ => {}
        }

        match self.map(event) {
            Some(part) => self.started(part),
            None => Vec::new(),
        }
    }

    fn finish(&mut self) -> Vec<Value> {
        if !self.started || self.errored {
            return Vec::new();
        }

        let mut parts = vec![json!({ "type": "finish-step" })];
        if let Some(reason) = self.reason {
            parts.push(json!({
                "type": "finish",
                "finishReason": finish_reason(reason),
                "messageMetadata": {
                    "usage": {
                        "inputTokens": self.usage.input_tokens,
                        "outputTokens": self.usage.output_tokens,
                        "totalTokens": self.usage.total_tokens(),
                        "reasoningTokens": self.usage.reasoning_tokens,
                        "cachedInputTokens": self.usage.cache_read_tokens,
                    },
                },
            }));
        }

        parts
    }

    fn fail(&mut self) -> Vec<Value> {
        self.errored = true;

        self.started(json!({ "type": "error", "errorText": "An error occurred." }))
    }

    fn errored(&self) -> bool {
        self.errored
    }

    fn terminator(&self) -> Option<&'static str> {
        Some("[DONE]")
    }
}

/// The SDK's name for a finish reason, `other` for one it doesn't know.
fn finish_reason(reason: FinishReason) -> &'static str {
    match reason {
        FinishReason::Stop => "stop",
        FinishReason::ToolCalls => "tool-calls",
        FinishReason::Length => "length",
        FinishReason::ContentFilter => "content-filter",
        FinishReason::Error => "error",
        FinishReason::Continue | FinishReason::Cancelled | FinishReason::Unknown => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::{ToolCall, ToolResult};
    use crate::response::Citation;

    fn types(parts: &[Value]) -> Vec<&str> {
        parts
            .iter()
            .map(|part| part["type"].as_str().unwrap())
            .collect()
    }

    fn run(events: Vec<StreamEvent>) -> Vec<Value> {
        let mut protocol = Vercel::new("message".into());
        let mut parts: Vec<Value> = events
            .into_iter()
            .flat_map(|event| protocol.event(event))
            .collect();
        parts.extend(protocol.finish());
        parts
    }

    fn start() -> StreamEvent {
        StreamEvent::StreamStart {
            provider: "anthropic".into(),
            model: "claude".into(),
        }
    }

    fn end(reason: FinishReason, tokens: u64) -> StreamEvent {
        StreamEvent::StreamEnd {
            reason,
            usage: Usage {
                input_tokens: tokens,
                output_tokens: tokens,
                ..Usage::default()
            },
        }
    }

    fn result(id: &str, failed: bool) -> StreamEvent {
        StreamEvent::ToolResult(ToolResult {
            id: id.into(),
            name: "lookup".into(),
            arguments: json!({}),
            result: "42".into(),
            failed,
        })
    }

    #[test]
    fn a_text_stream_emits_start_delta_and_end_parts() {
        let parts = run(vec![
            start(),
            StreamEvent::TextStart {
                message_id: "t".into(),
            },
            StreamEvent::TextDelta {
                message_id: "t".into(),
                delta: "Hello".into(),
            },
            StreamEvent::TextEnd {
                message_id: "t".into(),
            },
            end(FinishReason::Stop, 3),
        ]);

        assert_eq!(
            types(&parts),
            [
                "start",
                "start-step",
                "text-start",
                "text-delta",
                "text-end",
                "finish-step",
                "finish"
            ]
        );
        assert_eq!(parts[0]["messageId"], "message");
        assert_eq!(parts[6]["finishReason"], "stop");
        assert_eq!(parts[6]["messageMetadata"]["usage"]["totalTokens"], 6);
    }

    #[test]
    fn a_multi_step_stream_emits_one_finish_with_combined_usage_and_the_final_reason() {
        let parts = run(vec![
            start(),
            StreamEvent::ToolCall(ToolCall::new("call", "lookup", json!({ "q": 1 }))),
            result("call", false),
            start(),
            StreamEvent::TextStart {
                message_id: "t".into(),
            },
            end(FinishReason::ToolCalls, 1),
            end(FinishReason::Stop, 2),
        ]);

        assert_eq!(
            types(&parts),
            [
                "start",
                "start-step",
                "tool-input-available",
                "tool-output-available",
                "finish-step",
                "start-step",
                "text-start",
                "finish-step",
                "finish"
            ]
        );
        assert_eq!(parts[3]["output"], "42");
        assert_eq!(parts[8]["finishReason"], "stop");
        assert_eq!(parts[8]["messageMetadata"]["usage"]["inputTokens"], 3);
    }

    #[test]
    fn a_failed_tool_call_streams_an_output_error_and_a_result_without_a_call_is_skipped() {
        let parts = run(vec![
            start(),
            StreamEvent::ToolCall(ToolCall::new("call", "lookup", json!({}))),
            result("call", true),
            result("elsewhere", false),
        ]);

        assert_eq!(types(&parts)[3], "tool-output-error");
        assert_eq!(parts[3]["errorText"], "42");
        assert!(!types(&parts).contains(&"tool-output-available"));
    }

    #[test]
    fn finish_reasons_outside_the_sdk_emit_as_other() {
        let parts = run(vec![
            start(),
            StreamEvent::TextStart {
                message_id: "t".into(),
            },
            end(FinishReason::Continue, 0),
        ]);

        assert_eq!(parts.last().unwrap()["finishReason"], "other");
        assert_eq!(finish_reason(FinishReason::ContentFilter), "content-filter");
    }

    #[test]
    fn a_failed_stream_emits_an_error_part_instead_of_a_finish() {
        let mut protocol = Vercel::new("message".into());
        protocol.event(start());
        let mut parts = protocol.event(StreamEvent::Error {
            kind: "overloaded_error".into(),
            message: "Overloaded".into(),
            usage: None,
        });
        parts.extend(protocol.event(end(FinishReason::Stop, 1)));
        parts.extend(protocol.finish());

        assert_eq!(types(&parts), ["start", "start-step", "error"]);
        assert!(protocol.errored());
    }

    #[test]
    fn an_application_failure_emits_a_masked_error_and_the_stream_still_ends_with_done() {
        let mut protocol = Vercel::new("message".into());
        let parts = protocol.fail();

        assert_eq!(types(&parts), ["start", "start-step", "error"]);
        assert_eq!(parts[2]["errorText"], "An error occurred.");
        assert_eq!(protocol.terminator(), Some("[DONE]"));
    }

    #[test]
    fn tool_input_and_citations_and_provider_tools_have_parts_of_their_own() {
        let parts = run(vec![
            start(),
            StreamEvent::ToolInputStart {
                tool_id: "call".into(),
                tool_name: "lookup".into(),
            },
            StreamEvent::ToolInputDelta {
                tool_id: "call".into(),
                delta: "{".into(),
            },
            StreamEvent::ToolInputError {
                tool_id: "call".into(),
                tool_name: "lookup".into(),
                input: "{".into(),
                error: "cut off".into(),
            },
            StreamEvent::Citation {
                message_id: "t".into(),
                citation: Citation {
                    url: "https://laravel.com".into(),
                    title: Some("Laravel".into()),
                },
            },
            StreamEvent::ProviderTool {
                provider: "anthropic".into(),
                item_id: "srv".into(),
                kind: "server_tool_use".into(),
                status: super::super::ProviderToolStatus::Completed,
                data: json!({}),
            },
        ]);

        assert_eq!(
            types(&parts)[2..],
            [
                "tool-input-start",
                "tool-input-delta",
                "tool-input-error",
                "source-url",
                "custom",
                "finish-step"
            ]
        );
        assert_eq!(parts[5]["title"], "Laravel");
        assert_eq!(parts[6]["kind"], "anthropic.server_tool_use");
        assert_eq!(
            parts[6]["providerMetadata"]["anthropic"]["status"],
            "completed"
        );
    }

    #[test]
    fn reasoning_and_an_untitled_citation_have_parts_of_their_own() {
        let parts = run(vec![
            start(),
            StreamEvent::ReasoningStart {
                reasoning_id: "r".into(),
            },
            StreamEvent::ReasoningDelta {
                reasoning_id: "r".into(),
                delta: "Hmm".into(),
            },
            StreamEvent::ReasoningEnd {
                reasoning_id: "r".into(),
            },
            StreamEvent::Citation {
                message_id: "t".into(),
                citation: Citation {
                    url: "https://laravel.com".into(),
                    title: None,
                },
            },
        ]);

        assert_eq!(
            types(&parts)[2..6],
            [
                "reasoning-start",
                "reasoning-delta",
                "reasoning-end",
                "source-url"
            ]
        );
        assert_eq!(parts[3]["delta"], "Hmm");
        assert_eq!(
            parts[5],
            json!({ "type": "source-url", "sourceId": "https://laravel.com", "url": "https://laravel.com" })
        );
    }
}
