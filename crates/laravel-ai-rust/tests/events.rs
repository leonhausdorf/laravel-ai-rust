//! The events of a run, and what a failing listener does to it.

mod common;

use common::*;
use laravel::event::{self, Event};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_ai::events::*;
use laravel_ai::prelude::*;
use laravel_ai::{Error, FinishReason, Message};

#[laravel::test(app = create)]
async fn a_prompt_dispatches_its_events_under_one_invocation_id(
    _app: Application,
) -> laravel::Result<()> {
    let events = event::fake();
    let _ai = Assistant::fake(["Hello!"]);

    let response = Assistant.prompt("Hi").await?;
    let id = response.invocation_id().to_owned();

    events.assert_dispatched_where::<PromptingAgent>(|event| {
        event.invocation_id == id
            && event.prompt == "Hi"
            && event.agent.ends_with("Assistant")
            && event.model == "claude-sonnet-5-5"
    });
    events.assert_dispatched_where::<AgentPrompted>(|event| {
        event.invocation_id == id && event.response.text() == "Hello!"
    });
    events.assert_dispatched_where::<StartingStep>(|event| {
        event.invocation_id == id && event.step == 0
    });
    events.assert_dispatched_where::<StepCompleted>(|event| {
        event.invocation_id == id
            && event.response.text == "Hello!"
            && event.provider == "anthropic"
            && !event.model.is_empty()
    });
    events.assert_not_dispatched::<AgentFailed>();
    events.assert_not_dispatched::<StreamingAgent>();

    Ok(())
}

#[laravel::test(app = create)]
async fn each_step_and_tool_call_of_a_run_dispatches_events(
    _app: Application,
) -> laravel::Result<()> {
    let events = event::fake();
    let _ai = NumberAgent::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!({}))),
        "72019".into(),
    ]);

    let response = NumberAgent.prompt("Generate a number").await?;

    events.assert_dispatched_times::<StartingStep>(2);
    events.assert_dispatched_times::<StepCompleted>(2);
    let starting = events.dispatched::<StartingStep>();
    assert_eq!(starting[0].messages, [Message::user("Generate a number")]);
    assert!(!starting[0].is_final_step);
    assert_eq!(starting[1].messages.len(), 3);
    assert!(matches!(starting[1].messages[2], Message::ToolResults(_)));

    let completed = events.dispatched::<StepCompleted>();
    assert_eq!(completed[0].response.finish_reason, FinishReason::ToolCalls);
    assert_eq!(completed[1].response.finish_reason, FinishReason::Stop);

    let invoking = events.dispatched::<InvokingTool>();
    let invoked = events.dispatched::<ToolInvoked>();
    assert_eq!(invoking.len(), 1);
    assert_eq!(invoking[0].invocation_id, response.invocation_id());
    assert_eq!(invoking[0].tool, "fixed_number");
    assert_eq!(
        invoked[0].tool_invocation_id,
        invoking[0].tool_invocation_id
    );
    assert_eq!(invoked[0].result, "72019");

    Ok(())
}

/// Always fails.
#[tool]
async fn broken() -> laravel::Result<String> {
    Err(laravel::Error::msg("the tool broke"))
}

#[agent(max_steps = 3)]
struct Broken;

impl Agent for Broken {
    fn instructions(&self) -> String {
        "You try.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![broken]
    }
}

#[laravel::test(app = create)]
async fn a_failing_tool_dispatches_tool_failed_and_the_run_continues(
    _app: Application,
) -> laravel::Result<()> {
    let events = event::fake();
    let _ai = Broken::fake([
        FakeResponse::from(ToolCall::new("call_1", "broken", json!({}))),
        "It broke.".into(),
    ]);

    let response = Broken.prompt("Try").await?;

    assert_eq!(response.text(), "It broke.");
    events.assert_dispatched_where::<ToolFailed>(|event| {
        event.tool == "broken" && event.error.to_string().contains("the tool broke")
    });
    events.assert_not_dispatched::<ToolInvoked>();
    events.assert_dispatched::<AgentPrompted>();

    Ok(())
}

#[laravel::test(app = create)]
async fn a_failing_step_dispatches_step_failed_and_agent_failed_instead_of_agent_prompted(
    _app: Application,
) {
    let events = event::fake();
    let _http = client::fake().with(ANTHROPIC, 529);

    let error = Assistant.prompt("Hi").await.unwrap_err();

    assert!(error.is_retryable());
    events.assert_dispatched_where::<StepFailed>(|event| {
        event.provider == "anthropic" && event.model == "claude-sonnet-5-5"
    });
    events.assert_dispatched_where::<AgentFailed>(|event| {
        event.prompt == "Hi" && event.error.is_retryable()
    });
    events.assert_not_dispatched::<StepCompleted>();
    events.assert_not_dispatched::<AgentPrompted>();
}

#[laravel::test(app = create)]
async fn a_stream_dispatches_its_events_once_it_ends(_app: Application) -> laravel::Result<()> {
    let events = event::fake();
    let _ai = Assistant::fake(["Hello there"]);

    let stream = Assistant.prompt("Hi").stream().await?;
    let id = stream.invocation_id().to_owned();
    events.assert_not_dispatched::<StreamingAgent>();
    collect(stream).await;

    events.assert_dispatched_where::<StreamingAgent>(|event| event.invocation_id == id);
    events.assert_dispatched_where::<AgentStreamed>(|event| {
        event.invocation_id == id
            && event.response.steps().len() == 1
            && event.response.text() == "Hello there"
            && event.response.raw().is_none()
    });
    events.assert_dispatched_times::<StartingStep>(1);
    events.assert_not_dispatched::<PromptingAgent>();
    events.assert_not_dispatched::<AgentPrompted>();

    Ok(())
}

#[laravel::test(app = create)]
async fn a_failing_stream_dispatches_agent_failed_instead_of_agent_streamed(
    _app: Application,
) -> laravel::Result<()> {
    let events = event::fake();
    let _http = client::fake().with(ANTHROPIC, 401);

    let results: Vec<_> =
        laravel::stream::StreamExt::collect::<Vec<_>>(Assistant.prompt("Hi").stream().await?).await;

    assert!(matches!(
        results.last(),
        Some(Err(Error::InvalidApiKey { .. }))
    ));
    events.assert_dispatched::<AgentFailed>();
    events.assert_dispatched::<StepFailed>();
    events.assert_not_dispatched::<AgentStreamed>();

    Ok(())
}

fn with_failing_listener() -> Application {
    configure()
        .with_events(|events, _| {
            events.listen(async |_event: Event<ToolInvoked>| -> laravel::Result<()> {
                Err(laravel::Error::msg("the listener failed"))
            });
        })
        .create()
}

#[laravel::test(app = with_failing_listener)]
async fn a_failing_listener_fails_the_run_rather_than_the_tool(_app: Application) {
    let _ai = NumberAgent::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!({}))),
        "72019".into(),
    ]);

    let error = NumberAgent.prompt("Generate a number").await.unwrap_err();

    assert!(
        matches!(&error, Error::Application(error) if error.to_string().contains("the listener failed"))
    );
}
