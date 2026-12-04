//! Reading a streamed Messages API response: server-sent events of content blocks that start,
//! grow by deltas, and stop.

use std::collections::BTreeMap;

use futures_util::stream::{Stream, StreamExt};
use laravel::http::client::{self, ServerSentEvent};
use laravel::stream::try_stream;
use serde_json::{Map, Value, json};

use super::errors;
use super::response::{
    self, fetched, is_provider_tool_block, is_provider_tool_result, searched, separator,
};
use crate::error::Result;
use crate::messages::{Message, ToolCall};
use crate::provider::{StepChunk, StepStream};
use crate::response::{Citation, FinishReason};
use crate::streaming::{ProviderToolStatus, StreamEvent};
use crate::usage::Usage;

pub(super) fn chunks(
    provider: String,
    model: String,
    messages: &[Message],
    events: impl Stream<Item = std::result::Result<ServerSentEvent, client::Error>>
    + Send
    + Unpin
    + 'static,
) -> StepStream {
    let mut step = StreamedStep::new(provider, model, messages);
    let mut events = events;

    Box::pin(try_stream! {
        while let Some(event) = events.next().await {
            let event = event.map_err(|error| errors::from_client(&step.provider, error))?;
            let data: Value = match serde_json::from_str(event.data()) {
                Ok(data) => data,
                // Keep-alive comments and pings carry nothing to read...
                Err(_) => continue,
            };

            for chunk in step.read(&data) {
                yield chunk?;
            }
        }

        for chunk in step.finish() {
            yield chunk;
        }
    })
}

/// A tool call whose input is still arriving.
struct PendingToolCall {
    id: String,
    name: String,
    input: String,
}

struct StreamedStep {
    provider: String,
    model: String,
    message_id: String,
    reasoning_id: String,
    text_started: bool,
    reasoning_started: bool,
    stream_started: bool,
    block_kind: String,
    block_index: usize,
    block_text: String,
    thinking: String,
    signature: String,
    provider_tool_input: String,
    tool_calls: BTreeMap<usize, PendingToolCall>,
    incomplete_tool_calls: Vec<(ToolCall, String)>,
    content: BTreeMap<usize, Value>,
    after_tool: bool,
    last_text: String,
    message_usage: Map<String, Value>,
    usage: Option<Usage>,
    stop_reason: String,
    cited: Vec<String>,
}

impl StreamedStep {
    fn new(provider: String, model: String, messages: &[Message]) -> Self {
        let mut step = Self {
            provider,
            model,
            message_id: laravel::str::uuid7().to_string(),
            reasoning_id: String::new(),
            text_started: false,
            reasoning_started: false,
            stream_started: false,
            block_kind: String::new(),
            block_index: 0,
            block_text: String::new(),
            thinking: String::new(),
            signature: String::new(),
            provider_tool_input: String::new(),
            tool_calls: BTreeMap::new(),
            incomplete_tool_calls: Vec::new(),
            content: BTreeMap::new(),
            after_tool: false,
            last_text: String::new(),
            message_usage: Map::new(),
            usage: None,
            stop_reason: String::new(),
            cited: Vec::new(),
        };
        step.continue_paused_turn(messages);
        step
    }

    /// A turn resumed after `pause_turn` picks up where the paused answers ended, so text after
    /// a provider tool there is set apart as it would be within one answer.
    fn continue_paused_turn(&mut self, messages: &[Message]) {
        let paused = messages
            .iter()
            .rev()
            .map_while(|message| match message {
                Message::Assistant(answer) => Some(answer),
                _ => None,
            })
            .collect::<Vec<_>>();

        for answer in paused.into_iter().rev() {
            let Some(replay) = answer
                .replay
                .as_ref()
                .filter(|replay| replay.driver == "anthropic")
            else {
                continue;
            };
            for block in replay
                .content
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
            {
                let kind = block["type"].as_str().unwrap_or_default();
                let text = block["text"].as_str().unwrap_or_default();

                if kind == "text" && !text.is_empty() {
                    text.clone_into(&mut self.last_text);
                    self.after_tool = false;
                } else if is_provider_tool_block(kind) {
                    self.after_tool = true;
                }
            }
        }
    }

    fn read(&mut self, data: &Value) -> Vec<Result<StepChunk>> {
        let event = |event| Ok(StepChunk::Event(event));

        match data["type"].as_str().unwrap_or_default() {
            "error" => {
                let kind = data["error"]["type"].as_str().unwrap_or("unknown_error");
                let message = data["error"]["message"].as_str().unwrap_or("Unknown error");
                let usage = self.usage.or_else(|| {
                    (!self.message_usage.is_empty())
                        .then(|| response::usage(&Value::Object(self.message_usage.clone())))
                });

                vec![
                    event(StreamEvent::Error {
                        kind: kind.to_owned(),
                        message: message.to_owned(),
                        usage,
                    }),
                    Err(errors::from_stream(&self.provider, kind, message)),
                ]
            }
            "message_start" if !self.stream_started => {
                self.stream_started = true;
                self.message_usage = data["message"]["usage"]
                    .as_object()
                    .cloned()
                    .unwrap_or_default();

                vec![event(StreamEvent::StreamStart {
                    provider: self.provider.clone(),
                    model: data["message"]["model"]
                        .as_str()
                        .unwrap_or(&self.model)
                        .to_owned(),
                })]
            }
            "content_block_start" => self.block_started(data).into_iter().map(event).collect(),
            "content_block_delta" => self.block_grew(data).into_iter().map(event).collect(),
            "content_block_stop" => self.block_stopped(data).into_iter().map(event).collect(),
            "message_delta" => {
                if let Some(reason) = data["delta"]["stop_reason"].as_str() {
                    reason.clone_into(&mut self.stop_reason);
                }
                // The usage of a message delta counts the whole message so far...
                self.usage = Some(response::merged_usage(&self.message_usage, &data["usage"]));

                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn block_started(&mut self, data: &Value) -> Vec<StreamEvent> {
        let block = &data["content_block"];
        let kind = block["type"].as_str().unwrap_or_default().to_owned();
        let index = data["index"]
            .as_u64()
            .map_or(self.content.len(), |index| index as usize);
        let mut events = Vec::new();

        self.block_index = index;
        if is_provider_tool_block(&kind) {
            self.after_tool = true;
        }

        match kind.as_str() {
            "text" => {
                self.block_text.clear();
                events.extend(self.start_text());
            }
            "thinking" => {
                self.thinking.clear();
                self.signature.clear();
                events.extend(self.start_reasoning());
            }
            "tool_use" => {
                let call = PendingToolCall {
                    id: block["id"].as_str().unwrap_or_default().to_owned(),
                    name: block["name"].as_str().unwrap_or_default().to_owned(),
                    input: String::new(),
                };
                if !call.id.is_empty() && !call.name.is_empty() {
                    events.push(StreamEvent::ToolInputStart {
                        tool_id: call.id.clone(),
                        tool_name: call.name.clone(),
                    });
                }
                self.tool_calls.insert(index, call);
            }
            "server_tool_use" => {
                self.provider_tool_input.clear();
                events.push(self.provider_tool(
                    block["id"].as_str(),
                    &kind,
                    block,
                    ProviderToolStatus::Started,
                ));
            }
            result if is_provider_tool_result(result) => {
                if result == "web_fetch_tool_result"
                    && let Some(citation) = fetched(block)
                {
                    events.extend(self.cite(citation));
                }
                let item = block["tool_use_id"].as_str().or(block["id"].as_str());
                events.push(self.provider_tool(
                    item,
                    &kind,
                    block,
                    ProviderToolStatus::ResultReceived,
                ));
            }
            _ => {}
        }

        if block.is_object() {
            self.content.insert(index, block.clone());
        }
        self.block_kind = kind;

        events
    }

    fn block_grew(&mut self, data: &Value) -> Vec<StreamEvent> {
        let delta = &data["delta"];
        let mut events = Vec::new();

        match delta["type"].as_str().unwrap_or_default() {
            "text_delta" => {
                let text = delta["text"].as_str().unwrap_or_default();
                if text.is_empty() {
                    return events;
                }

                let separator = if self.after_tool && !self.last_text.is_empty() {
                    separator(&self.last_text, text)
                } else {
                    ""
                };
                self.after_tool = false;
                text.clone_into(&mut self.last_text);

                events.extend(self.start_text());
                self.block_text.push_str(text);
                events.push(StreamEvent::TextDelta {
                    message_id: self.message_id.clone(),
                    delta: format!("{separator}{text}"),
                });
            }
            "thinking_delta" => {
                let thinking = delta["thinking"].as_str().unwrap_or_default();
                if thinking.is_empty() {
                    return events;
                }

                events.extend(self.start_reasoning());
                self.thinking.push_str(thinking);
                events.push(StreamEvent::ReasoningDelta {
                    reasoning_id: self.reasoning_id.clone(),
                    delta: thinking.to_owned(),
                });
            }
            "signature_delta" => self
                .signature
                .push_str(delta["signature"].as_str().unwrap_or_default()),
            "citations_delta" if self.block_kind == "text" => {
                if let Some(citation) = searched(&delta["citation"]) {
                    events.extend(self.cite(citation));
                }
            }
            "input_json_delta" => {
                let partial = delta["partial_json"].as_str().unwrap_or_default();

                if self.block_kind == "tool_use"
                    && let Some(call) = self.tool_calls.get_mut(&self.block_index)
                {
                    call.input.push_str(partial);
                    if !partial.is_empty() && !call.id.is_empty() && !call.name.is_empty() {
                        events.push(StreamEvent::ToolInputDelta {
                            tool_id: call.id.clone(),
                            delta: partial.to_owned(),
                        });
                    }
                } else if self.block_kind == "server_tool_use" {
                    self.provider_tool_input.push_str(partial);
                }
            }
            _ => {}
        }

        events
    }

    fn block_stopped(&mut self, data: &Value) -> Vec<StreamEvent> {
        let index = data["index"]
            .as_u64()
            .map_or(self.block_index, |index| index as usize);
        let kind = std::mem::take(&mut self.block_kind);
        let mut events = Vec::new();

        match kind.as_str() {
            // The block ends, but the step's message goes on: Anthropic opens a text block for
            // each cited span, while the stream reports the step as one message...
            "text" => {
                if let Some(block) = self.content.get_mut(&index) {
                    block["text"] = json!(self.block_text);
                }
            }
            "thinking" if self.reasoning_started => {
                if let Some(block) = self.content.get_mut(&index) {
                    block["thinking"] = json!(self.thinking);
                    block["signature"] = json!(self.signature);
                }
                events.push(StreamEvent::ReasoningEnd {
                    reasoning_id: std::mem::take(&mut self.reasoning_id),
                });
                self.reasoning_started = false;
            }
            "tool_use" => {
                if let Some(call) = self.tool_calls.remove(&index) {
                    let arguments = parse_input(&call.input);
                    if let Some(block) = self.content.get_mut(&index) {
                        block["input"] = arguments.clone();
                    }

                    let tool_call = ToolCall::new(call.id, call.name, arguments);
                    if is_complete(&call.input) {
                        events.push(StreamEvent::ToolCall(tool_call));
                    } else {
                        self.incomplete_tool_calls.push((tool_call, call.input));
                    }
                }
            }
            "server_tool_use" => {
                if let Some(block) = self.content.get_mut(&index) {
                    if !self.provider_tool_input.is_empty() {
                        block["input"] = parse_input(&self.provider_tool_input);
                    }
                    let block = block.clone();
                    events.push(self.provider_tool(
                        block["id"].as_str(),
                        &kind,
                        &block,
                        ProviderToolStatus::Completed,
                    ));
                }
            }
            _ => {}
        }

        events
    }

    fn finish(&mut self) -> Vec<StepChunk> {
        let mut chunks = Vec::new();

        // The text ends once the step does, rather than with each block, so the step is one message...
        if self.text_started {
            chunks.push(StepChunk::Event(StreamEvent::TextEnd {
                message_id: self.message_id.clone(),
            }));
        }

        let finish_reason = response::finish_reason(&self.stop_reason);

        // A call the token limit cut off is left for the run to report as failed...
        for (call, input) in std::mem::take(&mut self.incomplete_tool_calls) {
            if !(finish_reason == FinishReason::Length && !is_complete(&input)) {
                chunks.push(StepChunk::Event(StreamEvent::ToolCall(call)));
            }
        }

        let content = Value::Array(std::mem::take(&mut self.content).into_values().collect());
        chunks.push(StepChunk::Finished(Box::new(response::step(
            &self.provider,
            &self.model,
            content,
            self.usage.unwrap_or_default(),
            finish_reason,
        ))));

        chunks
    }

    fn start_text(&mut self) -> Option<StreamEvent> {
        if self.text_started {
            return None;
        }
        self.text_started = true;

        Some(StreamEvent::TextStart {
            message_id: self.message_id.clone(),
        })
    }

    fn start_reasoning(&mut self) -> Option<StreamEvent> {
        if self.reasoning_started {
            return None;
        }
        self.reasoning_started = true;
        self.reasoning_id = laravel::str::uuid7().to_string();

        Some(StreamEvent::ReasoningStart {
            reasoning_id: self.reasoning_id.clone(),
        })
    }

    fn cite(&mut self, citation: Citation) -> Option<StreamEvent> {
        if self.cited.contains(&citation.url) {
            return None;
        }
        self.cited.push(citation.url.clone());

        Some(StreamEvent::Citation {
            message_id: self.message_id.clone(),
            citation,
        })
    }

    fn provider_tool(
        &self,
        item: Option<&str>,
        kind: &str,
        block: &Value,
        status: ProviderToolStatus,
    ) -> StreamEvent {
        StreamEvent::ProviderTool {
            provider: self.provider.clone(),
            item_id: item.unwrap_or_default().to_owned(),
            kind: kind.to_owned(),
            status,
            data: block.clone(),
        }
    }
}

fn parse_input(input: &str) -> Value {
    if input.is_empty() {
        return json!({});
    }

    serde_json::from_str(input).unwrap_or_else(|_| json!({}))
}

/// Whether a streamed tool input arrived whole rather than cut off partway.
fn is_complete(input: &str) -> bool {
    input.is_empty() || serde_json::from_str::<Value>(input).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(step: &mut StreamedStep, data: &[Value]) -> Vec<StreamEvent> {
        let mut events: Vec<StreamEvent> = data
            .iter()
            .flat_map(|data| step.read(data))
            .filter_map(|chunk| match chunk {
                Ok(StepChunk::Event(event)) => Some(event),
                _ => None,
            })
            .collect();
        events.extend(step.finish().into_iter().filter_map(|chunk| match chunk {
            StepChunk::Event(event) => Some(event),
            StepChunk::Finished(_) => None,
        }));
        events
    }

    #[test]
    fn text_blocks_split_around_a_citation_stay_one_message() {
        let mut step = StreamedStep::new("anthropic".into(), "claude".into(), &[]);
        let streamed = events(
            &mut step,
            &[
                json!({ "type": "message_start", "message": { "model": "claude", "usage": { "input_tokens": 3 } } }),
                json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "" } }),
                json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": "Laravel " } }),
                json!({ "type": "content_block_stop", "index": 0 }),
                json!({ "type": "content_block_start", "index": 1, "content_block": { "type": "text", "text": "" } }),
                json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "text_delta", "text": "rocks." } }),
                json!({ "type": "content_block_stop", "index": 1 }),
            ],
        );

        let starts = streamed
            .iter()
            .filter(|event| matches!(event, StreamEvent::TextStart { .. }))
            .count();
        let ends = streamed
            .iter()
            .filter(|event| matches!(event, StreamEvent::TextEnd { .. }))
            .count();

        assert_eq!((starts, ends), (1, 1));
    }

    fn paused(content: Value) -> Message {
        Message::Assistant(crate::messages::AssistantMessage {
            replay: Some(crate::messages::Replay {
                driver: "anthropic".into(),
                content,
            }),
            ..Default::default()
        })
    }

    fn first_delta(messages: &[Message]) -> String {
        let mut step = StreamedStep::new("anthropic".into(), "claude".into(), messages);
        events(&mut step, &[
            json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "" } }),
            json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": "more" } }),
        ])
        .into_iter()
        .find_map(|event| match event {
            StreamEvent::TextDelta { delta, .. } => Some(delta),
            _ => None,
        })
        .unwrap()
    }

    #[test]
    fn a_continued_turn_sets_text_apart_only_after_a_provider_tool() {
        let text = json!([{ "type": "text", "text": "Searching" }]);
        let tool = json!([
            { "type": "text", "text": "Searching" },
            { "type": "server_tool_use", "id": "srv", "name": "web_search", "input": {} },
        ]);
        let ended_line = json!([
            { "type": "text", "text": "Searching\n" },
            { "type": "server_tool_use", "id": "srv", "name": "web_search", "input": {} },
        ]);

        assert_eq!(
            first_delta(&[Message::user("Hi"), paused(text.clone())]),
            "more"
        );
        assert_eq!(
            first_delta(&[Message::user("Hi"), paused(tool.clone())]),
            "\n\nmore"
        );
        assert_eq!(
            first_delta(&[Message::user("Hi"), paused(ended_line)]),
            "more"
        );
        // A turn paused twice continues after both answers...
        assert_eq!(
            first_delta(&[Message::user("Hi"), paused(text), paused(tool)]),
            "\n\nmore"
        );
        assert_eq!(first_delta(&[Message::user("Hi")]), "more");
    }

    fn error_usage(data: &[Value]) -> Option<Usage> {
        let mut step = StreamedStep::new("anthropic".into(), "claude".into(), &[]);
        let error =
            json!({ "type": "error", "error": { "type": "api_error", "message": "Internal" } });

        events(&mut step, &[data, &[error]].concat())
            .into_iter()
            .find_map(|event| match event {
                StreamEvent::Error { usage, .. } => Some(usage),
                _ => None,
            })?
    }

    #[test]
    fn an_error_carries_the_usage_reported_before_it() {
        let start = json!({ "type": "message_start", "message": { "usage": { "input_tokens": 10, "output_tokens": 1 } } });
        let delta =
            json!({ "type": "message_delta", "delta": {}, "usage": { "output_tokens": 7 } });

        assert_eq!(error_usage(&[]), None);
        assert_eq!(
            error_usage(std::slice::from_ref(&start)).map(|usage| usage.output_tokens),
            Some(1)
        );
        assert_eq!(
            error_usage(&[start, delta]).map(|usage| (usage.input_tokens, usage.output_tokens)),
            Some((10, 7))
        );
    }

    #[test]
    fn an_error_event_is_followed_by_its_error() {
        let mut step = StreamedStep::new("anthropic".into(), "claude".into(), &[]);

        let chunks = step.read(&json!({ "type": "error", "error": { "type": "rate_limit_error", "message": "Slow down" } }));

        assert!(matches!(
            chunks[0],
            Ok(StepChunk::Event(StreamEvent::Error { .. }))
        ));
        assert!(matches!(chunks[1], Err(crate::Error::RateLimited { .. })));
    }
}
