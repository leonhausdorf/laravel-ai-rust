//! Faking agents in tests, and asserting what they were prompted with.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use common::*;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use laravel_ai::{Error, FinishReason};

#[laravel::test(app = create)]
async fn a_faked_agent_answers_in_order_then_with_a_placeholder(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake();
    let ai = Assistant::fake(["First answer", "Second answer"]);

    let first = Assistant.prompt("Hello").await?;
    let second = Assistant.prompt("Hello again").await?;
    let third = Assistant
        .prompt("one two three four five six seven eight nine ten eleven")
        .await?;

    assert_eq!(first.text(), "First answer");
    assert_eq!(second.text(), "Second answer");
    assert_eq!(
        third.text(),
        "Fake response for prompt: one two three four five six seven eight nine ten..."
    );
    assert_eq!(first.provider(), "anthropic");
    assert_eq!(first.model(), "claude-sonnet-5-5");
    assert_eq!(first.finish_reason(), FinishReason::Stop);
    http.assert_nothing_sent();

    ai.assert_prompted(|prompt| prompt.prompt == "Hello")
        .assert_prompted(|prompt| prompt.contains("again"))
        .assert_not_prompted(|prompt| prompt.contains("Goodbye"))
        .assert_prompted_count(3);

    Ok(())
}

#[laravel::test(app = create)]
async fn the_recorded_prompt_names_the_provider_and_model_it_ran_on(
    _app: Application,
) -> laravel::Result<()> {
    let ai = Assistant::fake(["Hi"]);

    Assistant.prompt("Hello").model("claude-haiku-5-5").await?;

    assert_eq!(ai.prompts()[0].model, "claude-haiku-5-5");
    assert_eq!(ai.prompts()[0].provider, "anthropic");

    Ok(())
}

#[laravel::test(app = create)]
async fn a_fake_may_answer_each_prompt_with_a_closure_or_fail(
    _app: Application,
) -> laravel::Result<()> {
    let _ai = Assistant::fake_using(|prompt| {
        if prompt.contains("fail") {
            FakeResponse::from(Error::Overloaded {
                provider: "anthropic".into(),
                status: Some(529),
            })
        } else {
            FakeResponse::text(format!("You said: {}", prompt.prompt))
        }
    });

    let answered = Assistant.prompt("Hello").await?;
    let failed = Assistant.prompt("Please fail").await.unwrap_err();

    assert_eq!(answered.text(), "You said: Hello");
    assert!(failed.is_retryable());

    Ok(())
}

#[laravel::test(app = create)]
async fn a_fake_that_prevents_stray_prompts_fails_once_it_runs_out(
    _app: Application,
) -> laravel::Result<()> {
    let _ai = Assistant::fake(["Only answer"]).prevent_stray_prompts();

    Assistant.prompt("First").await?;
    let error = Assistant.prompt("Second").await.unwrap_err();

    assert!(matches!(error, Error::StrayPrompt(prompt) if prompt == "Second"));

    Ok(())
}

#[laravel::test(app = create)]
async fn an_agent_that_was_never_prompted_passes_assert_never_prompted(
    _app: Application,
) -> laravel::Result<()> {
    let ai = Assistant::fake(["Hi"]);
    let other = NumberAgent::fake(["72019"]);

    NumberAgent.prompt("A number").await?;

    ai.assert_never_prompted();
    other.assert_prompted_count(1);
    let failure = catch_unwind(AssertUnwindSafe(|| {
        ai.assert_prompted(|prompt| prompt.contains("anything"));
    }));
    assert!(failure.is_err());

    Ok(())
}

#[laravel::test(app = create)]
async fn faking_one_agent_leaves_the_others_alone(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("From the provider"));
    let _ai = NumberAgent::fake(["From the fake"]);

    let faked = NumberAgent.prompt("Hi").await?;
    let real = Assistant.prompt("Hi").await?;

    assert_eq!(faked.text(), "From the fake");
    assert_eq!(real.text(), "From the provider");
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = create)]
async fn dropping_the_fake_restores_the_provider_or_the_fake_before_it(
    _app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(ANTHROPIC, text("From the provider"));
    let outer = Assistant::fake_using(|_| "Outer");

    let inner = Assistant::fake(["Inner"]);
    assert_eq!(Assistant.prompt("Hi").await?.text(), "Inner");
    drop(inner);
    assert_eq!(Assistant.prompt("Hi").await?.text(), "Outer");
    drop(outer);
    assert_eq!(Assistant.prompt("Hi").await?.text(), "From the provider");

    Ok(())
}

#[laravel::test(app = create)]
async fn a_faked_stream_streams_the_reasoning_and_text_a_word_at_a_time(
    _app: Application,
) -> laravel::Result<()> {
    let _ai =
        Assistant::fake([FakeResponse::text("Hello there world").with_reasoning("Short thought")]);

    let events = collect(Assistant.prompt("Hi").stream().await?).await;

    let deltas: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            StreamEvent::TextDelta { delta, .. } => Some(delta.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(deltas, ["Hello", " there", " world"]);
    assert!(
        matches!(events[0], StreamEvent::StreamStart { ref provider, .. } if provider == "anthropic")
    );
    assert!(matches!(events[1], StreamEvent::ReasoningStart { .. }));
    assert!(matches!(
        events.last(),
        Some(StreamEvent::StreamEnd {
            reason: FinishReason::Stop,
            ..
        })
    ));

    Ok(())
}

#[laravel::test(app = create)]
async fn a_faked_stream_calls_tools_and_streams_no_text_for_an_empty_answer(
    _app: Application,
) -> laravel::Result<()> {
    let _ai = NumberAgent::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!({}))),
        "".into(),
    ]);

    let events = collect(NumberAgent.prompt("A number").stream().await?).await;

    assert!(matches!(&events[1], StreamEvent::ToolCall(call) if call.name == "fixed_number"));
    assert!(matches!(&events[2], StreamEvent::ToolResult(result) if result.result == "72019"));
    assert!(matches!(events[3], StreamEvent::StreamStart { .. }));
    assert!(matches!(events[4], StreamEvent::StreamEnd { .. }));
    assert_eq!(events.len(), 5);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_faked_agent_runs_its_tools_like_a_real_one(_app: Application) -> laravel::Result<()> {
    let ai = NumberAgent::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!({}))),
        "The number is 72019.".into(),
    ]);

    let response = NumberAgent.prompt("Generate a number").await?;

    assert_eq!(response.text(), "The number is 72019.");
    assert_eq!(response.steps().len(), 2);
    assert_eq!(response.steps()[0].finish_reason, FinishReason::ToolCalls);
    ai.assert_prompted_count(1);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_faked_answer_may_cite_sources_and_streams_them(
    _app: Application,
) -> laravel::Result<()> {
    let laravel = laravel_ai::Citation {
        url: "https://laravel.com".into(),
        title: Some("Laravel".into()),
    };
    let _ai = Assistant::fake([
        FakeResponse::text("Laravel is a framework.").with_citations([laravel.clone()]),
        FakeResponse::text("Laravel is a framework.").with_citations([laravel.clone()]),
        FakeResponse::text("Nothing cited."),
    ]);

    let prompted = Assistant.prompt("What is Laravel?").await?;
    let streamed = collect(Assistant.prompt("What is Laravel?").stream().await?).await;
    let uncited = collect(Assistant.prompt("Anything?").stream().await?).await;

    assert_eq!(prompted.citations().collect::<Vec<_>>(), [&laravel]);
    assert!(streamed.iter().any(
        |event| matches!(event, StreamEvent::Citation { citation, .. } if *citation == laravel)
    ));
    assert!(
        !uncited
            .iter()
            .any(|event| matches!(event, StreamEvent::Citation { .. }))
    );

    Ok(())
}
