//! Prompts against Anthropic's real API. They run only when `ANTHROPIC_API_KEY` is set, and
//! `ANTHROPIC_LIVE_MODEL` picks the model, `claude-haiku-5-5` unless set:
//!
//! ```shell
//! ANTHROPIC_API_KEY=sk-ant-... cargo test -p laravel-ai-rust --test live -- --nocapture
//! ```

use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use laravel_ai::{AiServiceProvider, FinishReason};

/// The model to prompt, or `None` to skip the test because no key is set.
fn live_model() -> Option<String> {
    if std::env::var("ANTHROPIC_API_KEY").map_or(true, |key| key.trim().is_empty()) {
        eprintln!("skipped: set ANTHROPIC_API_KEY to prompt Anthropic's API");
        return None;
    }

    Some(std::env::var("ANTHROPIC_LIVE_MODEL").unwrap_or_else(|_| "claude-haiku-5-5".to_owned()))
}

fn live() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("AI_DEFAULT_PROVIDER", "anthropic")
        .with_providers(|providers| {
            providers.add(AiServiceProvider);
        })
        .create()
}

#[agent(max_tokens = 256)]
struct Live;

impl Agent for Live {
    fn instructions(&self) -> String {
        "Answer in as few words as possible.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![secret_number]
    }
}

/// Returns the secret number. Call it whenever someone asks for the secret number.
#[tool]
async fn secret_number() -> laravel::Result<String> {
    Ok("72019".to_owned())
}

#[laravel::test(app = live)]
async fn a_live_prompt_answers(_app: Application) -> laravel::Result<()> {
    let Some(model) = live_model() else {
        return Ok(());
    };

    let response = Live
        .prompt("Reply with the word pong.")
        .model(model)
        .await?;

    assert!(
        response.text().to_lowercase().contains("pong"),
        "{}",
        response.text()
    );
    assert!(response.usage().input_tokens > 0 && response.usage().output_tokens > 0);
    assert!(response.raw().is_some());

    Ok(())
}

#[laravel::test(app = live)]
async fn a_live_stream_streams_text_and_ends(_app: Application) -> laravel::Result<()> {
    use laravel::stream::TryStreamExt;

    let Some(model) = live_model() else {
        return Ok(());
    };

    let events: Vec<StreamEvent> = Live
        .prompt("Count from one to five in words.")
        .model(model)
        .stream()
        .await?
        .try_collect()
        .await?;

    let text: String = events
        .iter()
        .filter_map(|event| match event {
            StreamEvent::TextDelta { delta, .. } => Some(delta.as_str()),
            _ => None,
        })
        .collect();
    assert!(text.to_lowercase().contains("five"), "{text}");
    assert!(matches!(
        events.first(),
        Some(StreamEvent::StreamStart { .. })
    ));
    assert!(
        matches!(events.last(), Some(StreamEvent::StreamEnd { usage, .. }) if usage.output_tokens > 0)
    );

    Ok(())
}

#[laravel::test(app = live)]
async fn a_live_prompt_calls_a_tool(_app: Application) -> laravel::Result<()> {
    let Some(model) = live_model() else {
        return Ok(());
    };

    let response = Live
        .prompt("What is the secret number? Use your tool.")
        .model(model)
        .await?;

    assert_eq!(
        response.tool_calls().next().map(|call| call.name.as_str()),
        Some("secret_number")
    );
    assert!(response.text().contains("72019"), "{}", response.text());
    assert_eq!(response.finish_reason(), FinishReason::Stop);

    Ok(())
}
