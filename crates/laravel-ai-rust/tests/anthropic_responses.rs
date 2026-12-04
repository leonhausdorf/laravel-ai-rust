//! What the Anthropic driver reads from a response, how it runs the tool loop, and how it fails.

mod common;

use common::*;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use laravel_ai::{Error, FinishReason, Message};

#[laravel::test(app = create)]
async fn the_text_and_usage_are_read_from_the_response(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        json!({
            "id": "msg_123",
            "type": "message",
            "model": "claude-sonnet-4-6",
            "content": [{ "type": "text", "text": "Hello" }],
            "stop_reason": "end_turn",
            "usage": {
                "input_tokens": 10,
                "output_tokens": 5,
                "cache_read_input_tokens": 100,
                "cache_creation_input_tokens": 20,
                "output_tokens_details": { "thinking_tokens": 3 },
            },
        }),
    );

    let response = Assistant.prompt("Hi").await?;

    assert_eq!(response.text(), "Hello");
    assert_eq!(response.to_string(), "Hello");
    assert_eq!(response.provider(), "anthropic");
    assert_eq!(response.model(), "claude-sonnet-4-6");
    assert_eq!(response.finish_reason(), FinishReason::Stop);
    assert_eq!(response.usage().input_tokens, 130);
    assert_eq!(response.usage().output_tokens, 5);
    assert_eq!(response.usage().cache_read_tokens, Some(100));
    assert_eq!(response.usage().cache_write_tokens, Some(20));
    assert_eq!(response.usage().reasoning_tokens, Some(3));
    assert_eq!(response.usage().uncached_input_tokens(), 10);
    assert_eq!(response.steps().len(), 1);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_response_without_cache_or_reasoning_details_reports_none(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(ANTHROPIC, text("Hello"));

    let usage = *Assistant.prompt("Hi").await?.usage();

    assert_eq!(
        (
            usage.cache_read_tokens,
            usage.cache_write_tokens,
            usage.reasoning_tokens
        ),
        (None, None, None)
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn thinking_blocks_become_the_reasoning_and_redacted_thinking_adds_none(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        content(
            json!([
                { "type": "thinking", "thinking": "First, the question.", "signature": "sig1" },
                { "type": "text", "text": "4" },
                { "type": "redacted_thinking", "data": "abc" },
                { "type": "thinking", "thinking": "Then, the answer.", "signature": "sig2" },
                { "type": "text", "text": "2" },
            ]),
            "end_turn",
        ),
    );

    let response = Assistant.prompt("Hi").await?;

    assert_eq!(response.text(), "42");
    assert_eq!(
        response.reasoning(),
        "First, the question.\n\nThen, the answer."
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn text_around_a_provider_tool_is_set_apart_and_citations_are_collected(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        content(
            json!([
                { "type": "text", "text": "Let me look." },
                { "type": "server_tool_use", "id": "srv_1", "name": "web_search", "input": { "query": "laravel" } },
                { "type": "web_search_tool_result", "tool_use_id": "srv_1", "content": [] },
                {
                    "type": "text",
                    "text": "Laravel is a framework",
                    "citations": [{ "type": "web_search_result_location", "url": "https://laravel.com", "title": "Laravel" }],
                },
                { "type": "text", "text": " for artisans." },
                { "type": "server_tool_use", "id": "srv_2", "name": "web_fetch", "input": { "url": "https://laravel.com/docs" } },
                {
                    "type": "web_fetch_tool_result",
                    "tool_use_id": "srv_2",
                    "content": { "type": "web_fetch_result", "url": "https://laravel.com/docs", "content": { "title": "Docs" } },
                },
                {
                    "type": "web_fetch_tool_result",
                    "tool_use_id": "srv_3",
                    "content": { "type": "web_fetch_tool_error", "error_code": "url_not_accessible" },
                },
                { "type": "text", "text": "\nRead the docs." },
            ]),
            "end_turn",
        ),
    );

    let response = Assistant.prompt("What is Laravel?").await?;

    // No blank line is added where the model already began a new line...
    assert_eq!(
        response.text(),
        "Let me look.\n\nLaravel is a framework for artisans.\nRead the docs."
    );
    let citations: Vec<_> = response.citations().collect();
    assert_eq!(citations.len(), 2);
    assert_eq!(citations[1].url, "https://laravel.com/docs");
    assert_eq!(citations[0].url, "https://laravel.com");
    assert_eq!(citations[0].title.as_deref(), Some("Laravel"));

    Ok(())
}

#[laravel::test(app = create)]
async fn a_tool_call_runs_the_tool_and_sends_its_result_in_a_follow_up(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(tool_call("fixed_number", "toolu_1", json!({})))
            .push(text("The number is 72019.")),
    );

    let response = NumberAgent.prompt("Generate a number").await?;

    assert_eq!(response.text(), "The number is 72019.");
    assert_eq!(response.steps().len(), 2);
    assert_eq!(response.usage().input_tokens, 20);
    let results: Vec<_> = response.tool_results().collect();
    assert_eq!(results[0].result, "72019");
    assert!(!results[0].failed);
    assert_eq!(response.tool_calls().count(), 1);
    assert_eq!(response.messages().len(), 3);
    assert!(matches!(&response.messages()[1], Message::ToolResults(results) if results.len() == 1));

    let follow_up = &bodies(&http)[1]["messages"];
    assert_eq!(follow_up[0]["content"][0]["text"], "Generate a number");
    assert_eq!(
        follow_up[1],
        json!({
            "role": "assistant",
            "content": [{ "type": "tool_use", "id": "toolu_1", "name": "fixed_number", "input": {} }],
        })
    );
    assert_eq!(
        follow_up[2],
        json!({
            "role": "user",
            "content": [{ "type": "tool_result", "tool_use_id": "toolu_1", "content": "72019" }],
        })
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn tools_run_when_the_message_ends_with_end_turn_but_not_with_max_tokens(
    _app: Application,
) -> laravel::Result<()> {
    let call =
        json!([{ "type": "tool_use", "id": "toolu_1", "name": "fixed_number", "input": {} }]);
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(content(call.clone(), "end_turn"))
            .push(text("Done."))
            .push(content(call, "max_tokens")),
    );

    let ended = NumberAgent.prompt("Generate a number").await?;
    let cut_off = NumberAgent.prompt("Generate a number").await?;

    assert_eq!(ended.text(), "Done.");
    assert_eq!(cut_off.finish_reason(), FinishReason::Length);
    assert_eq!(cut_off.tool_results().count(), 0);
    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_paused_turn_continues_with_its_answer_replayed(
    _app: Application,
) -> laravel::Result<()> {
    let paused = json!([
        { "type": "server_tool_use", "id": "srv_1", "name": "web_search", "input": [] },
        { "type": "web_search_tool_result", "tool_use_id": "srv_1", "content": [] },
        { "type": "text", "text": "Searching" },
    ]);
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(content(paused.clone(), "pause_turn"))
            .push(text("Found it.")),
    );

    let response = Assistant.prompt("Search").await?;

    assert_eq!(response.text(), "Found it.");
    let replayed = &bodies(&http)[1]["messages"][1];
    assert_eq!(replayed["role"], "assistant");
    assert_eq!(replayed["content"][0]["input"], json!({}));
    assert_eq!(replayed["content"][1], paused[1]);
    assert_eq!(replayed["content"][2], paused[2]);

    Ok(())
}

#[laravel::test(app = create)]
async fn thinking_is_replayed_verbatim_with_its_signature(
    _app: Application,
) -> laravel::Result<()> {
    let blocks = json!([
        { "type": "thinking", "thinking": "I need a number.", "signature": "sig" },
        { "type": "tool_use", "id": "toolu_1", "name": "fixed_number", "input": {} },
    ]);
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(content(blocks.clone(), "tool_use"))
            .push(text("72019")),
    );

    NumberAgent.prompt("Generate a number").await?;

    assert_eq!(bodies(&http)[1]["messages"][1]["content"], blocks);

    Ok(())
}

#[agent(max_steps = 2)]
struct TwoSteps;

impl Agent for TwoSteps {
    fn instructions(&self) -> String {
        "You generate numbers.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![fixed_number]
    }
}

#[laravel::test(app = create)]
async fn max_steps_limits_how_deep_the_tool_loop_goes(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, tool_call("fixed_number", "toolu_1", json!({})));

    let response = TwoSteps.prompt("Generate numbers").await?;

    http.assert_sent_count(2);
    let results: Vec<_> = response.tool_results().collect();
    assert_eq!(results[0].result, "72019");
    assert!(results[1].failed);
    assert_eq!(
        results[1].result,
        "The agent reached its maximum number of steps without running this tool call."
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn the_raw_http_response_of_each_step_is_kept(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(
                client::response()
                    .header("request-id", "first")
                    .json(tool_call("fixed_number", "toolu_1", json!({}))),
            )
            .push(
                client::response()
                    .header("request-id", "second")
                    .json(text("Done.")),
            ),
    );

    let response = NumberAgent.prompt("Generate a number").await?;

    assert_eq!(
        response.raw().and_then(|raw| raw.header("request-id")),
        Some("second")
    );
    assert_eq!(
        response.steps()[0]
            .raw
            .as_ref()
            .and_then(|raw| raw.header("request-id")),
        Some("first")
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn http_errors_become_typed_errors(_app: Application) {
    let failure =
        |status: u16, body: serde_json::Value| client::response().status(status).json(body);
    let _http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(failure(401, json!({ "type": "error", "error": { "type": "authentication_error", "message": "invalid x-api-key" } })))
            .push(failure(429, json!({ "type": "error", "error": { "type": "rate_limit_error", "message": "Slow down" } })))
            .push(failure(400, json!({ "type": "error", "error": { "type": "invalid_request_error", "message": "Your credit balance is too low" } })))
            .push(failure(529, json!({ "type": "error", "error": { "type": "overloaded_error", "message": "Overloaded" } })))
            .push(failure(503, json!({})))
            .push(failure(402, json!({})))
            .push(failure(400, json!({ "type": "error", "error": { "type": "invalid_request_error", "message": "messages: field required" } })))
            .push(client::response().json(json!({ "type": "error", "error": { "type": "api_error", "message": "Internal" } })))
            .push(client::failed_connection()),
    );

    let mut errors = Vec::new();
    for _ in 0..9 {
        errors.push(Assistant.prompt("Hi").await.unwrap_err());
    }

    assert!(
        matches!(&errors[0], Error::InvalidApiKey { message, .. } if message == "invalid x-api-key")
    );
    assert!(matches!(
        &errors[1],
        Error::RateLimited {
            retry_after: None,
            ..
        }
    ));
    assert!(matches!(&errors[2], Error::InsufficientCredits { .. }));
    assert!(matches!(
        &errors[3],
        Error::Overloaded {
            status: Some(529),
            ..
        }
    ));
    assert!(matches!(
        &errors[4],
        Error::Overloaded {
            status: Some(503),
            ..
        }
    ));
    assert!(matches!(&errors[5], Error::InsufficientCredits { .. }));
    assert!(
        matches!(&errors[6], Error::Provider { kind, message, .. } if kind == "invalid_request_error" && message == "messages: field required")
    );
    assert!(matches!(&errors[7], Error::Provider { kind, .. } if kind == "api_error"));
    assert!(matches!(&errors[8], Error::Connection { .. }));

    let retryable: Vec<bool> = errors.iter().map(Error::is_retryable).collect();
    assert_eq!(
        retryable,
        [false, true, false, true, true, false, false, false, true]
    );
}

#[laravel::test(app = create)]
async fn a_short_retry_after_is_waited_for_once_before_failing(
    _app: Application,
) -> laravel::Result<()> {
    let limited = || {
        client::response()
            .status(429)
            .header("retry-after", "1")
            .json(json!({}))
    };
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(limited())
            .push(text("Hello"))
            .push(limited())
            .push(limited()),
    );

    let retried = Assistant.prompt("Hi").await?;
    let failed = Assistant.prompt("Hi").await.unwrap_err();

    assert_eq!(retried.text(), "Hello");
    assert!(
        matches!(failed, Error::RateLimited { retry_after: Some(wait), .. } if wait.as_secs() == 1)
    );
    http.assert_sent_count(4);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_long_retry_after_fails_at_once(_app: Application) {
    let http = client::fake().with(
        ANTHROPIC,
        client::response()
            .status(429)
            .header("retry-after", "60")
            .json(json!({})),
    );

    let error = Assistant.prompt("Hi").await.unwrap_err();

    assert!(error.is_retryable());
    http.assert_sent_count(1);
}

#[laravel::test(app = create)]
async fn an_error_converts_into_a_laravel_error_and_back(_app: Application) {
    let _http = client::fake().with(ANTHROPIC, 529);

    let error: laravel::Error = Assistant.prompt("Hi").await.unwrap_err().into();

    assert!(
        error
            .downcast_ref::<Error>()
            .is_some_and(Error::is_retryable)
    );
}

#[laravel::test(app = create)]
async fn credit_errors_and_rate_limits_are_told_apart(_app: Application) {
    let failure = |status: u16, error: serde_json::Value| {
        client::response()
            .status(status)
            .json(json!({ "error": error }))
    };
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            // A rate limit wins over words that sound like billing...
            .push(failure(
                429,
                json!({ "type": "rate_limit_error", "message": "Billing period limit" }),
            ))
            .push(failure(
                429,
                json!({ "code": "insufficient_quota", "message": "No quota" }),
            ))
            // Credit codes only count with a 429...
            .push(failure(
                400,
                json!({ "code": "insufficient_quota", "message": "Bad request" }),
            ))
            .push(client::response().status(429).body("Too many requests"))
            .push(failure(
                400,
                json!({ "type": "invalid_request_error", "message": 42 }),
            ))
            // A credit error isn't worth waiting for...
            .push(
                client::response()
                    .status(429)
                    .header("retry-after", "1")
                    .json(
                        json!({ "error": { "type": "insufficient_quota", "message": "No quota" } }),
                    ),
            ),
    );

    let mut errors = Vec::new();
    for _ in 0..6 {
        errors.push(Assistant.prompt("Hi").await.unwrap_err());
    }

    assert!(matches!(&errors[0], Error::RateLimited { .. }));
    assert!(matches!(&errors[1], Error::InsufficientCredits { .. }));
    assert!(matches!(&errors[2], Error::Provider { message, .. } if message == "Bad request"));
    assert!(matches!(&errors[3], Error::RateLimited { .. }));
    assert!(matches!(&errors[4], Error::Provider { kind, .. } if kind == "invalid_request_error"));
    assert!(matches!(&errors[5], Error::InsufficientCredits { .. }));
    http.assert_sent_count(6);
}
