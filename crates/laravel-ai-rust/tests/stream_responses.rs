//! Returning a streamed answer from a handler, as AG-UI or as the Vercel AI SDK's stream.

mod common;

use common::*;
use laravel::http::client;
use laravel::http::sse::EventStream;
use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use serde_json::Value;

async fn ag_ui() -> laravel::Result<EventStream> {
    Ok(NumberAgent
        .prompt("Generate a number")
        .stream()
        .await?
        .into_ag_ui())
}

async fn vercel() -> laravel::Result<EventStream> {
    Ok(NumberAgent
        .prompt("Generate a number")
        .stream()
        .await?
        .into_vercel())
}

fn with_chat_routes() -> Application {
    configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/ag-ui", ag_ui);
                route.get("/vercel", vercel);
            });
        })
        .create()
}

/// The data of each event the response streamed.
fn data(body: &str) -> Vec<String> {
    body.lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .map(str::to_owned)
        .collect()
}

fn parts(body: &str) -> Vec<Value> {
    data(body)
        .iter()
        .filter_map(|data| serde_json::from_str(data).ok())
        .collect()
}

fn types(parts: &[Value]) -> Vec<&str> {
    parts
        .iter()
        .filter_map(|part| part["type"].as_str())
        .collect()
}

#[laravel::test(app = with_chat_routes)]
async fn an_ag_ui_stream_wraps_the_run_in_run_and_step_events(app: Application) {
    let _ai = NumberAgent::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!({}))),
        "It is 72019.".into(),
    ]);

    let response = app.get("/ag-ui").await;

    response
        .assert_ok()
        .assert_header_contains("content-type", "text/event-stream")
        .assert_header("cache-control", "no-cache, no-transform")
        .assert_header("x-accel-buffering", "no");
    let body = response.text();
    assert!(!body.contains("event: update"), "AG-UI events have no name");
    assert!(!body.contains("</stream>"));

    let parts = parts(&body);
    assert_eq!(
        types(&parts),
        [
            "RUN_STARTED",
            "STEP_STARTED",
            "TOOL_CALL_START",
            "TOOL_CALL_ARGS",
            "TOOL_CALL_END",
            "TOOL_CALL_RESULT",
            "STEP_FINISHED",
            "STEP_STARTED",
            "TEXT_MESSAGE_START",
            "TEXT_MESSAGE_CONTENT",
            "TEXT_MESSAGE_CONTENT",
            "TEXT_MESSAGE_CONTENT",
            "TEXT_MESSAGE_END",
            "STEP_FINISHED",
            "RUN_FINISHED",
        ]
    );
    assert_eq!(parts[0]["runId"], parts[14]["runId"]);
    assert!(
        parts[0]["threadId"]
            .as_str()
            .is_some_and(|thread| !thread.is_empty())
    );
    assert_eq!(parts[5]["content"], "72019");
    assert_eq!(parts[14]["metadata"]["finishReason"], "stop");
}

#[laravel::test(app = with_chat_routes)]
async fn a_vercel_stream_is_one_message_of_steps_ended_by_done(app: Application) {
    let _ai = NumberAgent::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!({}))),
        "It is 72019.".into(),
    ]);

    let response = app.get("/vercel").await;

    response
        .assert_ok()
        .assert_header("x-vercel-ai-ui-message-stream", "v1")
        .assert_header_contains("content-type", "text/event-stream");
    let body = response.text();
    assert_eq!(data(&body).last().map(String::as_str), Some("[DONE]"));

    let parts = parts(&body);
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
            "text-delta",
            "text-delta",
            "text-delta",
            "text-end",
            "finish-step",
            "finish",
        ]
    );
    assert_eq!(parts[3]["output"], "72019");
}

#[laravel::test(app = with_chat_routes)]
async fn a_provider_error_streams_as_a_run_error(app: Application) {
    let _http = client::fake().with(
        ANTHROPIC,
        sse(&[
            message_start(),
            json!({ "type": "error", "error": { "type": "overloaded_error", "message": "Overloaded" } }),
        ]),
    );

    let parts = parts(&app.get("/ag-ui").await.assert_ok().text());

    assert_eq!(types(&parts), ["RUN_STARTED", "STEP_STARTED", "RUN_ERROR"]);
    assert_eq!(parts[2]["code"], "overloaded_error");
}

#[laravel::test(app = with_chat_routes)]
async fn an_application_failure_streams_a_masked_error(app: Application) {
    let _http = client::fake().with(ANTHROPIC, 401);

    let ag_ui = parts(&app.get("/ag-ui").await.assert_ok().text());
    let vercel = app.get("/vercel").await.assert_ok().text();

    assert_eq!(types(&ag_ui), ["RUN_STARTED", "STEP_STARTED", "RUN_ERROR"]);
    assert_eq!(ag_ui[2]["message"], "An error occurred.");
    assert_eq!(types(&parts(&vercel)), ["start", "start-step", "error"]);
    assert_eq!(data(&vercel).last().map(String::as_str), Some("[DONE]"));
}
