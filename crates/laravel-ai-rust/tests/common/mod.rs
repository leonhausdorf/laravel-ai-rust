//! The test application, test agents and tools, and Anthropic responses to fake.

#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_ai::AiServiceProvider;
use laravel_ai::prelude::*;
use serde_json::Value;

pub const ANTHROPIC: &str = "api.anthropic.com/*";

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("AI_DEFAULT_PROVIDER", "anthropic"),
            ("ANTHROPIC_API_KEY", "test-key"),
            ("ANTHROPIC_URL", "https://api.anthropic.com/v1"),
        ])
        .with_providers(|providers| {
            providers.add(AiServiceProvider);
        })
}

pub fn create() -> Application {
    configure().create()
}

/// An agent with nothing but instructions.
#[agent]
pub struct Assistant;

impl Agent for Assistant {
    fn instructions(&self) -> String {
        "You are a helpful assistant.".to_owned()
    }
}

/// An agent with a tool that always returns the same number.
#[agent]
pub struct NumberAgent;

impl Agent for NumberAgent {
    fn instructions(&self) -> String {
        "You generate numbers.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![fixed_number]
    }
}

/// Generates a number.
#[tool]
pub async fn fixed_number() -> laravel::Result<String> {
    Ok("72019".to_owned())
}

/// A Messages API response that answers with text.
pub fn text(text: &str) -> Value {
    json!({
        "id": "msg_123",
        "type": "message",
        "role": "assistant",
        "model": "claude-sonnet-4-6",
        "content": [{ "type": "text", "text": text }],
        "stop_reason": "end_turn",
        "usage": { "input_tokens": 10, "output_tokens": 5 },
    })
}

/// A Messages API response that calls a tool.
pub fn tool_call(name: &str, id: &str, input: Value) -> Value {
    json!({
        "id": "msg_tool",
        "type": "message",
        "role": "assistant",
        "model": "claude-sonnet-4-6",
        "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }],
        "stop_reason": "tool_use",
        "usage": { "input_tokens": 10, "output_tokens": 5 },
    })
}

/// A Messages API response of these content blocks.
pub fn content(blocks: Value, stop_reason: &str) -> Value {
    json!({
        "id": "msg_123",
        "type": "message",
        "role": "assistant",
        "model": "claude-sonnet-4-6",
        "content": blocks,
        "stop_reason": stop_reason,
        "usage": { "input_tokens": 10, "output_tokens": 5 },
    })
}

/// A streamed Messages API response of these events.
pub fn sse(events: &[Value]) -> client::FakeResponse {
    let body: String = events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap_or("message")
            )
        })
        .collect();

    client::response()
        .header("content-type", "text/event-stream")
        .body(body)
}

pub fn message_start() -> Value {
    json!({
        "type": "message_start",
        "message": {
            "id": "msg_1",
            "model": "claude-sonnet-4-6",
            "role": "assistant",
            "content": [],
            "usage": { "input_tokens": 10, "output_tokens": 0 },
        },
    })
}

pub fn block_start(index: u64, block: Value) -> Value {
    json!({ "type": "content_block_start", "index": index, "content_block": block })
}

pub fn block_delta(index: u64, delta: Value) -> Value {
    json!({ "type": "content_block_delta", "index": index, "delta": delta })
}

pub fn block_stop(index: u64) -> Value {
    json!({ "type": "content_block_stop", "index": index })
}

pub fn text_delta(index: u64, text: &str) -> Value {
    block_delta(index, json!({ "type": "text_delta", "text": text }))
}

pub fn message_delta(stop_reason: &str, output_tokens: u64) -> Value {
    json!({
        "type": "message_delta",
        "delta": { "stop_reason": stop_reason },
        "usage": { "output_tokens": output_tokens },
    })
}

pub fn message_stop() -> Value {
    json!({ "type": "message_stop" })
}

/// A whole streamed answer of text.
pub fn streamed_text(text: &str) -> client::FakeResponse {
    sse(&[
        message_start(),
        block_start(0, json!({ "type": "text", "text": "" })),
        text_delta(0, text),
        block_stop(0),
        message_delta("end_turn", 5),
        message_stop(),
    ])
}

/// A whole streamed answer that calls a tool.
pub fn streamed_tool_call(name: &str, id: &str, input: &str) -> client::FakeResponse {
    sse(&[
        message_start(),
        block_start(
            0,
            json!({ "type": "tool_use", "id": id, "name": name, "input": {} }),
        ),
        block_delta(
            0,
            json!({ "type": "input_json_delta", "partial_json": input }),
        ),
        block_stop(0),
        message_delta("tool_use", 5),
        message_stop(),
    ])
}

/// The JSON body of each request the fake recorded, in order.
pub fn bodies(http: &client::HttpFake) -> Vec<Value> {
    http.sent().iter().map(client::Request::data).collect()
}

/// Every event a stream carried, failing on an error.
pub async fn collect(stream: AgentStream) -> Vec<StreamEvent> {
    use laravel::stream::TryStreamExt;

    stream
        .try_collect()
        .await
        .expect("the stream should not fail")
}
