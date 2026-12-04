//! Streaming from Anthropic: its server-sent events become `StreamEvent`s.

mod common;

use common::*;
use laravel::http::client;
use laravel::stream::StreamExt;
use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use laravel_ai::streaming::ProviderToolStatus;
use laravel_ai::{Error, FinishReason, Usage};

fn kinds(events: &[StreamEvent]) -> Vec<&'static str> {
    events
        .iter()
        .map(|event| match event {
            StreamEvent::StreamStart { .. } => "stream_start",
            StreamEvent::TextStart { .. } => "text_start",
            StreamEvent::TextDelta { .. } => "text_delta",
            StreamEvent::TextEnd { .. } => "text_end",
            StreamEvent::ReasoningStart { .. } => "reasoning_start",
            StreamEvent::ReasoningDelta { .. } => "reasoning_delta",
            StreamEvent::ReasoningEnd { .. } => "reasoning_end",
            StreamEvent::ToolInputStart { .. } => "tool_input_start",
            StreamEvent::ToolInputDelta { .. } => "tool_input_delta",
            StreamEvent::ToolInputError { .. } => "tool_input_error",
            StreamEvent::ToolCall(_) => "tool_call",
            StreamEvent::ToolResult(_) => "tool_result",
            StreamEvent::Citation { .. } => "citation",
            StreamEvent::ProviderTool { .. } => "provider_tool",
            StreamEvent::Error { .. } => "error",
            StreamEvent::StreamEnd { .. } => "stream_end",
        })
        .collect()
}

fn text_of(events: &[StreamEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            StreamEvent::TextDelta { delta, .. } => Some(delta.as_str()),
            _ => None,
        })
        .collect()
}

#[laravel::test(app = create)]
async fn streaming_emits_the_text_and_one_stream_end_with_the_usage(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        sse(&[
            message_start(),
            block_start(0, json!({ "type": "text", "text": "" })),
            text_delta(0, "Hello"),
            text_delta(0, " world"),
            block_stop(0),
            message_delta("end_turn", 7),
            message_stop(),
        ]),
    );

    let stream = Assistant.prompt("Hi").stream().await?;
    let invocation_id = stream.invocation_id().to_owned();
    let events = collect(stream).await;

    assert!(!invocation_id.is_empty());
    assert_eq!(
        kinds(&events),
        [
            "stream_start",
            "text_start",
            "text_delta",
            "text_delta",
            "text_end",
            "stream_end"
        ]
    );
    assert_eq!(
        events[0],
        StreamEvent::StreamStart {
            provider: "anthropic".into(),
            model: "claude-sonnet-4-6".into()
        }
    );
    assert_eq!(text_of(&events), "Hello world");
    assert_eq!(
        events[5],
        StreamEvent::StreamEnd {
            reason: FinishReason::Stop,
            usage: Usage {
                input_tokens: 10,
                output_tokens: 7,
                ..Usage::default()
            },
        }
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn the_usage_of_a_message_delta_counts_the_whole_message(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        sse(&[
            message_start(),
            json!({
                "type": "message_delta",
                "delta": { "stop_reason": "end_turn" },
                "usage": { "input_tokens": 12, "output_tokens": 9, "cache_read_input_tokens": 30 },
            }),
        ]),
    );

    let events = collect(Assistant.prompt("Hi").stream().await?).await;

    assert!(matches!(
        events.last(),
        Some(StreamEvent::StreamEnd { usage, .. }) if usage.input_tokens == 42 && usage.output_tokens == 9 && usage.cache_read_tokens == Some(30)
    ));

    Ok(())
}

#[laravel::test(app = create)]
async fn a_thinking_block_streams_as_reasoning_outside_the_message(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        sse(&[
            message_start(),
            block_start(0, json!({ "type": "thinking", "thinking": "" })),
            block_delta(
                0,
                json!({ "type": "thinking_delta", "thinking": "Let me think." }),
            ),
            block_delta(0, json!({ "type": "signature_delta", "signature": "sig" })),
            block_stop(0),
            block_start(1, json!({ "type": "text", "text": "" })),
            text_delta(1, "42"),
            block_stop(1),
            message_delta("end_turn", 5),
        ]),
    );

    let events = collect(Assistant.prompt("Hi").stream().await?).await;

    assert_eq!(
        kinds(&events),
        [
            "stream_start",
            "reasoning_start",
            "reasoning_delta",
            "reasoning_end",
            "text_start",
            "text_delta",
            "text_end",
            "stream_end",
        ]
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn a_streamed_tool_call_streams_its_input_runs_the_tool_and_continues(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(streamed_tool_call("fixed_number", "toolu_1", "{}"))
            .push(streamed_text("The number is 72019.")),
    );

    let events = collect(NumberAgent.prompt("Generate a number").stream().await?).await;

    assert_eq!(
        kinds(&events),
        [
            "stream_start",
            "tool_input_start",
            "tool_input_delta",
            "tool_call",
            "tool_result",
            "stream_start",
            "text_start",
            "text_delta",
            "text_end",
            "stream_end",
        ]
    );
    assert!(
        matches!(&events[4], StreamEvent::ToolResult(result) if result.result == "72019" && result.id == "toolu_1")
    );
    assert!(matches!(
        events.last(),
        Some(StreamEvent::StreamEnd { reason: FinishReason::Stop, usage }) if usage.input_tokens == 20 && usage.output_tokens == 10
    ));
    assert_eq!(
        bodies(&http)[1]["messages"][2]["content"][0],
        json!({ "type": "tool_result", "tool_use_id": "toolu_1", "content": "72019" })
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn a_tool_call_the_token_limit_cut_off_is_reported_instead_of_called(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(
        ANTHROPIC,
        sse(&[
            message_start(),
            block_start(
                0,
                json!({ "type": "tool_use", "id": "toolu_1", "name": "fixed_number", "input": {} }),
            ),
            block_delta(
                0,
                json!({ "type": "input_json_delta", "partial_json": "{\"digits\": " }),
            ),
            block_stop(0),
            message_delta("max_tokens", 5),
        ]),
    );

    let events = collect(NumberAgent.prompt("Generate a number").stream().await?).await;

    assert_eq!(
        kinds(&events),
        [
            "stream_start",
            "tool_input_start",
            "tool_input_delta",
            "tool_input_error",
            "stream_end"
        ]
    );
    assert!(
        matches!(&events[3], StreamEvent::ToolInputError { tool_id, input, .. } if tool_id == "toolu_1" && input == "{\"digits\": ")
    );
    assert!(matches!(
        events.last(),
        Some(StreamEvent::StreamEnd {
            reason: FinishReason::Length,
            ..
        })
    ));
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = create)]
async fn tool_calls_run_when_a_streamed_message_ends_with_end_turn(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(sse(&[
                message_start(),
                block_start(0, json!({ "type": "tool_use", "id": "toolu_1", "name": "fixed_number", "input": {} })),
                block_stop(0),
                message_delta("end_turn", 5),
            ]))
            .push(streamed_text("Done.")),
    );

    let events = collect(NumberAgent.prompt("Generate a number").stream().await?).await;

    assert!(kinds(&events).contains(&"tool_result"));
    assert_eq!(text_of(&events), "Done.");
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test(app = create)]
async fn provider_tools_and_their_citations_stream_as_events(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        sse(&[
            message_start(),
            block_start(0, json!({ "type": "text", "text": "" })),
            text_delta(0, "Let me check."),
            block_stop(0),
            block_start(1, json!({ "type": "server_tool_use", "id": "srv_1", "name": "web_fetch", "input": {} })),
            block_delta(1, json!({ "type": "input_json_delta", "partial_json": "{\"url\":\"https://laravel.com\"}" })),
            block_stop(1),
            block_start(2, json!({
                "type": "web_fetch_tool_result",
                "tool_use_id": "srv_1",
                "content": { "type": "web_fetch_result", "url": "https://laravel.com", "content": { "title": "Laravel" } },
            })),
            block_stop(2),
            block_start(3, json!({ "type": "text", "text": "" })),
            text_delta(3, "It is a framework."),
            block_delta(3, json!({ "type": "citations_delta", "citation": { "type": "web_search_result_location", "url": "https://laravel.com", "title": "Laravel" } })),
            block_stop(3),
            message_delta("end_turn", 5),
        ]),
    );

    let events = collect(Assistant.prompt("What is Laravel?").stream().await?).await;

    assert_eq!(
        kinds(&events),
        [
            "stream_start",
            "text_start",
            "text_delta",
            "provider_tool",
            "provider_tool",
            "citation",
            "provider_tool",
            "text_delta",
            "text_end",
            "stream_end",
        ]
    );
    let statuses: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            StreamEvent::ProviderTool {
                status, item_id, ..
            } => Some((*status, item_id.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        statuses,
        [
            (ProviderToolStatus::Started, "srv_1"),
            (ProviderToolStatus::Completed, "srv_1"),
            (ProviderToolStatus::ResultReceived, "srv_1"),
        ]
    );
    assert_eq!(text_of(&events), "Let me check.\n\nIt is a framework.");

    Ok(())
}

#[laravel::test(app = create)]
async fn an_error_event_ends_the_stream_with_the_usage_so_far(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        sse(&[
            message_start(),
            block_start(0, json!({ "type": "text", "text": "" })),
            text_delta(0, "Hel"),
            json!({ "type": "error", "error": { "type": "overloaded_error", "message": "Overloaded" } }),
            text_delta(0, "lo"),
        ]),
    );

    let mut stream = Assistant.prompt("Hi").stream().await?;
    let mut events = Vec::new();
    let mut failure = None;
    while let Some(item) = stream.next().await {
        match item {
            Ok(event) => events.push(event),
            Err(error) => failure = Some(error),
        }
    }

    assert_eq!(
        kinds(&events),
        ["stream_start", "text_start", "text_delta", "error"]
    );
    assert!(matches!(
        &events[3],
        StreamEvent::Error { kind, message, usage: Some(usage) } if kind == "overloaded_error" && message == "Overloaded" && usage.input_tokens == 10
    ));
    assert!(matches!(
        failure,
        Some(Error::Overloaded { status: None, .. })
    ));

    Ok(())
}

#[laravel::test(app = create)]
async fn a_failed_request_fails_the_stream(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        client::response()
            .status(401)
            .json(json!({ "error": { "message": "invalid x-api-key" } })),
    );

    let results: Vec<_> = Assistant.prompt("Hi").stream().await?.collect().await;

    assert_eq!(results.len(), 1);
    assert!(matches!(&results[0], Err(Error::InvalidApiKey { .. })));

    Ok(())
}

#[laravel::test(app = create)]
async fn a_paused_streamed_turn_continues_and_sets_its_text_apart(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(sse(&[
                message_start(),
                block_start(0, json!({ "type": "text", "text": "" })),
                text_delta(0, "Searching"),
                block_stop(0),
                block_start(1, json!({ "type": "server_tool_use", "id": "srv_1", "name": "web_search", "input": {} })),
                block_stop(1),
                message_delta("pause_turn", 5),
            ]))
            .push(streamed_text("Found it.")),
    );

    let events = collect(Assistant.prompt("Search").stream().await?).await;

    assert_eq!(text_of(&events), "Searching\n\nFound it.");
    let replayed = &bodies(&http)[1]["messages"][1];
    assert_eq!(
        replayed["content"][0],
        json!({ "type": "text", "text": "Searching" })
    );
    assert_eq!(replayed["content"][1]["type"], "server_tool_use");

    Ok(())
}

#[laravel::test(app = create)]
async fn a_provider_error_mid_tool_input_fails_the_step_without_reporting_the_input(
    _app: Application,
) -> laravel::Result<()> {
    let events = laravel::event::fake();
    let _http = client::fake().with(
        ANTHROPIC,
        sse(&[
            message_start(),
            block_start(
                0,
                json!({ "type": "tool_use", "id": "toolu_1", "name": "fixed_number", "input": {} }),
            ),
            block_delta(
                0,
                json!({ "type": "input_json_delta", "partial_json": "{\"digits\": " }),
            ),
            json!({ "type": "error", "error": { "type": "api_error", "message": "Internal" } }),
        ]),
    );

    let results: Vec<_> = Assistant.prompt("Hi").stream().await?.collect().await;

    assert!(
        !results
            .iter()
            .any(|result| matches!(result, Ok(StreamEvent::ToolInputError { .. })))
    );
    assert!(
        matches!(results.last(), Some(Err(Error::Provider { kind, .. })) if kind == "api_error")
    );
    events.assert_dispatched::<laravel_ai::events::StepFailed>();
    events.assert_dispatched::<laravel_ai::events::AgentFailed>();
    events.assert_not_dispatched::<laravel_ai::events::AgentStreamed>();

    Ok(())
}
