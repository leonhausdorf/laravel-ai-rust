//! The [AG-UI](https://docs.ag-ui.com) protocol: a run of steps, each holding text messages,
//! reasoning and tool calls.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::{Protocol, StreamEvent};
use crate::messages::ToolCall;
use crate::response::FinishReason;
use crate::usage::Usage;

pub(super) struct AgUi {
    thread_id: String,
    run_id: String,
    step: u32,
    started: bool,
    finished: bool,
    errored: bool,
    /// The tool calls whose input streams, and whether any of it arrived yet.
    streaming_tool_calls: HashMap<String, bool>,
    usage: Option<Usage>,
    reason: Option<FinishReason>,
    provider: Option<String>,
    model: Option<String>,
}

impl AgUi {
    pub(super) fn new(thread_id: String, run_id: String) -> Self {
        Self {
            thread_id,
            run_id,
            step: 0,
            started: false,
            finished: false,
            errored: false,
            streaming_tool_calls: HashMap::new(),
            usage: None,
            reason: None,
            provider: None,
            model: None,
        }
    }

    fn begin_run(&mut self) -> Vec<Value> {
        self.started = true;

        vec![
            json!({ "type": "RUN_STARTED", "threadId": self.thread_id, "runId": self.run_id }),
            self.start_next_step(),
        ]
    }

    fn start_next_step(&mut self) -> Value {
        self.step += 1;

        json!({ "type": "STEP_STARTED", "stepName": self.step.to_string() })
    }

    fn step_finished(&self) -> Value {
        json!({ "type": "STEP_FINISHED", "stepName": self.step.to_string() })
    }

    fn run_finished(&self) -> Value {
        let mut part =
            json!({ "type": "RUN_FINISHED", "threadId": self.thread_id, "runId": self.run_id });

        if let Some(usage) = self.usage {
            let mut details = Map::new();
            if let Some(provider) = &self.provider {
                details.insert("provider".into(), json!(provider));
            }
            if let Some(model) = &self.model {
                details.insert("model".into(), json!(model));
            }
            details.insert("inputTokens".into(), json!(usage.input_tokens));
            details.insert("outputTokens".into(), json!(usage.output_tokens));
            details.insert("totalTokens".into(), json!(usage.total_tokens()));
            if let Some(reasoning) = usage.reasoning_tokens {
                details.insert("reasoningTokens".into(), json!(reasoning));
            }
            if let Some(cached) = usage.cache_read_tokens {
                details.insert("cachedInputTokens".into(), json!(cached));
            }
            part["usage"] = json!([details]);
        }
        if let Some(reason) = self.reason {
            part["metadata"] = json!({ "finishReason": reason.as_str() });
        }

        part
    }

    fn tool_call(&mut self, call: &ToolCall) -> Vec<Value> {
        let arguments = arguments_json(&call.arguments);

        match self.streaming_tool_calls.remove(&call.id) {
            None => vec![
                json!({ "type": "TOOL_CALL_START", "toolCallId": call.id, "toolCallName": call.name }),
                json!({ "type": "TOOL_CALL_ARGS", "toolCallId": call.id, "delta": arguments }),
                json!({ "type": "TOOL_CALL_END", "toolCallId": call.id }),
            ],
            // The start and the arguments were already sent...
            Some(true) => vec![json!({ "type": "TOOL_CALL_END", "toolCallId": call.id })],
            Some(false) => vec![
                json!({ "type": "TOOL_CALL_ARGS", "toolCallId": call.id, "delta": arguments }),
                json!({ "type": "TOOL_CALL_END", "toolCallId": call.id }),
            ],
        }
    }

    fn map(&mut self, event: StreamEvent) -> Vec<Value> {
        match event {
            StreamEvent::TextStart { message_id } => {
                vec![
                    json!({ "type": "TEXT_MESSAGE_START", "messageId": message_id, "role": "assistant" }),
                ]
            }
            StreamEvent::TextDelta { message_id, delta } => {
                vec![
                    json!({ "type": "TEXT_MESSAGE_CONTENT", "messageId": message_id, "delta": delta }),
                ]
            }
            StreamEvent::TextEnd { message_id } => {
                vec![json!({ "type": "TEXT_MESSAGE_END", "messageId": message_id })]
            }
            StreamEvent::ReasoningStart { reasoning_id } => vec![
                json!({ "type": "REASONING_START", "messageId": reasoning_id }),
                json!({ "type": "REASONING_MESSAGE_START", "messageId": reasoning_id, "role": "reasoning" }),
            ],
            StreamEvent::ReasoningDelta {
                reasoning_id,
                delta,
            } => {
                vec![
                    json!({ "type": "REASONING_MESSAGE_CONTENT", "messageId": reasoning_id, "delta": delta }),
                ]
            }
            StreamEvent::ReasoningEnd { reasoning_id } => vec![
                json!({ "type": "REASONING_MESSAGE_END", "messageId": reasoning_id }),
                json!({ "type": "REASONING_END", "messageId": reasoning_id }),
            ],
            StreamEvent::ToolInputStart { tool_id, tool_name } => {
                self.streaming_tool_calls.insert(tool_id.clone(), false);

                vec![
                    json!({ "type": "TOOL_CALL_START", "toolCallId": tool_id, "toolCallName": tool_name }),
                ]
            }
            StreamEvent::ToolInputDelta { tool_id, delta } => {
                self.streaming_tool_calls.insert(tool_id.clone(), true);

                vec![json!({ "type": "TOOL_CALL_ARGS", "toolCallId": tool_id, "delta": delta })]
            }
            StreamEvent::ToolInputError { tool_id, error, .. } => {
                if self.streaming_tool_calls.remove(&tool_id).is_none() {
                    return Vec::new();
                }

                // The result keeps a client from running a call whose arguments were cut off...
                vec![
                    json!({ "type": "TOOL_CALL_END", "toolCallId": tool_id }),
                    json!({
                        "type": "TOOL_CALL_RESULT",
                        "messageId": laravel::str::uuid7().to_string(),
                        "toolCallId": tool_id,
                        "content": error,
                        "role": "tool",
                        "metadata": { "error": error },
                    }),
                ]
            }
            StreamEvent::ToolCall(call) => self.tool_call(&call),
            StreamEvent::ToolResult(result) => {
                let mut part = json!({
                    "type": "TOOL_CALL_RESULT",
                    "messageId": laravel::str::uuid7().to_string(),
                    "toolCallId": result.id,
                    "content": result.result,
                    "role": "tool",
                });
                // The AG-UI tool result has no outcome of its own, so a failure travels as metadata...
                if result.failed {
                    part["metadata"] = json!({ "error": result.result });
                }

                vec![part]
            }
            StreamEvent::Citation { citation, .. } => {
                let mut value = json!({ "url": citation.url });
                if let Some(title) = citation.title {
                    value["title"] = json!(title);
                }

                vec![json!({ "type": "CUSTOM", "name": "citation", "value": value })]
            }
            StreamEvent::ProviderTool {
                provider,
                item_id,
                kind,
                status,
                data,
            } => vec![json!({
                "type": "CUSTOM",
                "name": "provider-tool",
                "value": { "provider": provider, "itemId": item_id, "type": kind, "data": data, "status": status },
            })],
            StreamEvent::Error { kind, message, .. } => {
                vec![json!({ "type": "RUN_ERROR", "message": message, "code": kind })]
            }
            StreamEvent::StreamStart { .. } | StreamEvent::StreamEnd { .. } => Vec::new(),
        }
    }

    fn started(&mut self, parts: Vec<Value>) -> Vec<Value> {
        if parts.is_empty() || self.started {
            return parts;
        }

        let mut started = self.begin_run();
        started.extend(parts);
        started
    }
}

impl Protocol for AgUi {
    fn event(&mut self, event: StreamEvent) -> Vec<Value> {
        if self.finished {
            return Vec::new();
        }

        match &event {
            StreamEvent::StreamStart { provider, model } => {
                self.provider = Some(provider.clone());
                self.model = Some(model.clone());

                return if self.started {
                    vec![self.step_finished(), self.start_next_step()]
                } else {
                    self.begin_run()
                };
            }
            // Each step's usage and reason wait for the run's final event...
            StreamEvent::StreamEnd { reason, usage } => {
                self.usage = Some(self.usage.unwrap_or_default() + *usage);
                self.reason = Some(*reason);

                return Vec::new();
            }
            // The error ends the run, so anything streamed after it is dropped...
            StreamEvent::Error { .. } => {
                self.errored = true;
                self.finished = true;
            }
            _ => {}
        }

        let parts = self.map(event);

        self.started(parts)
    }

    fn finish(&mut self) -> Vec<Value> {
        if !self.started || self.errored || self.finished {
            return Vec::new();
        }

        self.finished = true;

        vec![self.step_finished(), self.run_finished()]
    }

    fn fail(&mut self) -> Vec<Value> {
        if self.finished {
            return Vec::new();
        }

        self.finished = true;
        self.errored = true;

        self.started(vec![
            json!({ "type": "RUN_ERROR", "message": "An error occurred." }),
        ])
    }

    fn errored(&self) -> bool {
        self.errored
    }
}

/// A tool call's arguments as the JSON text of an object, `{}` when there are none.
fn arguments_json(arguments: &Value) -> String {
    match arguments {
        Value::Null => "{}".to_owned(),
        Value::Array(items) if items.is_empty() => "{}".to_owned(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::ToolResult;

    fn ag_ui() -> AgUi {
        AgUi::new("thread".into(), "run".into())
    }

    fn types(parts: &[Value]) -> Vec<&str> {
        parts
            .iter()
            .map(|part| part["type"].as_str().unwrap())
            .collect()
    }

    fn run(protocol: &mut AgUi, events: Vec<StreamEvent>) -> Vec<Value> {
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

    #[test]
    fn a_text_stream_emits_run_step_and_text_message_events() {
        let parts = run(
            &mut ag_ui(),
            vec![
                start(),
                StreamEvent::TextStart {
                    message_id: "m".into(),
                },
                StreamEvent::TextDelta {
                    message_id: "m".into(),
                    delta: "Hi".into(),
                },
                StreamEvent::TextEnd {
                    message_id: "m".into(),
                },
                StreamEvent::StreamEnd {
                    reason: FinishReason::Stop,
                    usage: Usage {
                        input_tokens: 10,
                        output_tokens: 5,
                        cache_read_tokens: Some(4),
                        ..Usage::default()
                    },
                },
            ],
        );

        assert_eq!(
            types(&parts),
            [
                "RUN_STARTED",
                "STEP_STARTED",
                "TEXT_MESSAGE_START",
                "TEXT_MESSAGE_CONTENT",
                "TEXT_MESSAGE_END",
                "STEP_FINISHED",
                "RUN_FINISHED",
            ]
        );
        assert_eq!(
            parts[0],
            json!({ "type": "RUN_STARTED", "threadId": "thread", "runId": "run" })
        );
        assert_eq!(parts[3]["delta"], "Hi");
        assert_eq!(
            parts[6]["usage"],
            json!([{
                "provider": "anthropic",
                "model": "claude",
                "inputTokens": 10,
                "outputTokens": 5,
                "totalTokens": 15,
                "cachedInputTokens": 4,
            }])
        );
        assert_eq!(parts[6]["metadata"], json!({ "finishReason": "stop" }));
    }

    #[test]
    fn a_multi_step_run_wraps_each_step_and_combines_their_usage() {
        let usage = Usage {
            input_tokens: 1,
            output_tokens: 2,
            ..Usage::default()
        };
        let parts = run(
            &mut ag_ui(),
            vec![
                start(),
                StreamEvent::ToolCall(ToolCall::new("call", "lookup", json!({}))),
                start(),
                StreamEvent::StreamEnd {
                    reason: FinishReason::Stop,
                    usage,
                },
                StreamEvent::StreamEnd {
                    reason: FinishReason::Stop,
                    usage,
                },
            ],
        );

        assert_eq!(
            types(&parts),
            [
                "RUN_STARTED",
                "STEP_STARTED",
                "TOOL_CALL_START",
                "TOOL_CALL_ARGS",
                "TOOL_CALL_END",
                "STEP_FINISHED",
                "STEP_STARTED",
                "STEP_FINISHED",
                "RUN_FINISHED",
            ]
        );
        assert_eq!(parts[6]["stepName"], "2");
        assert_eq!(parts[3]["delta"], "{}");
        assert_eq!(parts[8]["usage"][0]["totalTokens"], 6);
    }

    #[test]
    fn a_streamed_tool_input_sends_its_arguments_as_they_arrive_and_closes_the_call_once() {
        let mut protocol = ag_ui();
        let parts = run(
            &mut protocol,
            vec![
                start(),
                StreamEvent::ToolInputStart {
                    tool_id: "call".into(),
                    tool_name: "lookup".into(),
                },
                StreamEvent::ToolInputDelta {
                    tool_id: "call".into(),
                    delta: "{\"q\":".into(),
                },
                StreamEvent::ToolCall(ToolCall::new("call", "lookup", json!({ "q": 1 }))),
            ],
        );

        assert_eq!(
            types(&parts),
            [
                "RUN_STARTED",
                "STEP_STARTED",
                "TOOL_CALL_START",
                "TOOL_CALL_ARGS",
                "TOOL_CALL_END",
                "STEP_FINISHED",
                "RUN_FINISHED",
            ]
        );
    }

    #[test]
    fn a_tool_input_that_streamed_no_arguments_sends_them_with_its_call() {
        let parts = run(
            &mut ag_ui(),
            vec![
                start(),
                StreamEvent::ToolInputStart {
                    tool_id: "call".into(),
                    tool_name: "lookup".into(),
                },
                StreamEvent::ToolCall(ToolCall::new("call", "lookup", Value::Null)),
            ],
        );

        assert_eq!(
            types(&parts)[2..5],
            ["TOOL_CALL_START", "TOOL_CALL_ARGS", "TOOL_CALL_END"]
        );
        assert_eq!(parts[3]["delta"], "{}");
    }

    #[test]
    fn a_tool_input_that_never_completed_ends_the_call_as_failed() {
        let input_error = |tool_id: &str| StreamEvent::ToolInputError {
            tool_id: tool_id.into(),
            tool_name: "lookup".into(),
            input: "{\"q\":".into(),
            error: "cut off".into(),
        };
        let mut protocol = ag_ui();
        let mut parts = protocol.event(start());
        parts.extend(protocol.event(StreamEvent::ToolInputStart {
            tool_id: "call".into(),
            tool_name: "lookup".into(),
        }));
        parts.extend(protocol.event(input_error("call")));
        let unknown = protocol.event(input_error("never-started"));

        assert_eq!(types(&parts)[3..], ["TOOL_CALL_END", "TOOL_CALL_RESULT"]);
        assert_eq!(parts[4]["metadata"]["error"], "cut off");
        assert!(unknown.is_empty());
    }

    #[test]
    fn tool_results_carry_their_content_and_failures_carry_an_error() {
        let mut protocol = ag_ui();
        protocol.event(start());
        let succeeded = protocol.event(StreamEvent::ToolResult(ToolResult {
            id: "call".into(),
            name: "lookup".into(),
            arguments: json!({}),
            result: "{\"n\":1}".into(),
            failed: false,
        }));
        let failed = protocol.event(StreamEvent::ToolResult(ToolResult {
            id: "call".into(),
            name: "lookup".into(),
            arguments: json!({}),
            result: "The tool call failed: boom".into(),
            failed: true,
        }));

        assert_eq!(succeeded[0]["content"], "{\"n\":1}");
        assert!(succeeded[0].get("metadata").is_none());
        assert_eq!(failed[0]["metadata"]["error"], "The tool call failed: boom");
    }

    #[test]
    fn a_provider_error_ends_the_run_and_drops_what_follows() {
        let mut protocol = ag_ui();
        let parts = run(
            &mut protocol,
            vec![
                start(),
                StreamEvent::Error {
                    kind: "overloaded_error".into(),
                    message: "Overloaded".into(),
                    usage: None,
                },
                StreamEvent::TextStart {
                    message_id: "m".into(),
                },
                StreamEvent::StreamEnd {
                    reason: FinishReason::Stop,
                    usage: Usage::default(),
                },
            ],
        );

        assert_eq!(types(&parts), ["RUN_STARTED", "STEP_STARTED", "RUN_ERROR"]);
        assert_eq!(parts[2]["code"], "overloaded_error");
        assert!(protocol.errored());
        assert!(protocol.fail().is_empty());
    }

    #[test]
    fn a_failure_before_the_run_started_emits_a_masked_error_within_a_started_run() {
        let parts = ag_ui().fail();

        assert_eq!(types(&parts), ["RUN_STARTED", "STEP_STARTED", "RUN_ERROR"]);
        assert_eq!(parts[2]["message"], "An error occurred.");
    }

    #[test]
    fn citations_and_provider_tools_become_custom_events() {
        let mut protocol = ag_ui();
        protocol.event(start());
        let citation = protocol.event(StreamEvent::Citation {
            message_id: "m".into(),
            citation: crate::response::Citation {
                url: "https://laravel.com".into(),
                title: None,
            },
        });
        let provider_tool = protocol.event(StreamEvent::ProviderTool {
            provider: "anthropic".into(),
            item_id: "srv".into(),
            kind: "server_tool_use".into(),
            status: super::super::ProviderToolStatus::Started,
            data: json!({ "name": "web_search" }),
        });

        assert_eq!(
            citation[0],
            json!({ "type": "CUSTOM", "name": "citation", "value": { "url": "https://laravel.com" } })
        );
        assert_eq!(provider_tool[0]["value"]["status"], "started");
        assert_eq!(provider_tool[0]["value"]["type"], "server_tool_use");
    }

    #[test]
    fn reasoning_is_wrapped_in_reasoning_events() {
        let mut protocol = ag_ui();
        protocol.event(start());
        let mut parts = protocol.event(StreamEvent::ReasoningStart {
            reasoning_id: "r".into(),
        });
        parts.extend(protocol.event(StreamEvent::ReasoningDelta {
            reasoning_id: "r".into(),
            delta: "Hmm".into(),
        }));
        parts.extend(protocol.event(StreamEvent::ReasoningEnd {
            reasoning_id: "r".into(),
        }));

        assert_eq!(
            types(&parts),
            [
                "REASONING_START",
                "REASONING_MESSAGE_START",
                "REASONING_MESSAGE_CONTENT",
                "REASONING_MESSAGE_END",
                "REASONING_END",
            ]
        );
        assert_eq!(parts[1]["role"], "reasoning");
    }
}
