//! A provider of the application's own, built at runtime: what the run asks of it, step by step.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use futures_util::future::BoxFuture;
use futures_util::stream;
use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use laravel_ai::provider::{
    GeneratesText, Provider, StepChunk, StepResponse, StepStream, TextRequest,
};
use laravel_ai::{Error, FinishReason};

/// Answers each step with a tool call until it has called `calls` tools, then with text, and
/// keeps every request.
#[derive(Clone, Default)]
struct Recording {
    requests: Arc<Mutex<Vec<TextRequest>>>,
    calls: usize,
    /// End each stream before the step finishes.
    break_streams: bool,
}

impl Recording {
    fn requests(&self) -> Vec<TextRequest> {
        self.requests.lock().unwrap().clone()
    }

    fn answer(&self, request: &TextRequest) -> StepResponse {
        let mut requests = self.requests.lock().unwrap();
        requests.push(request.clone());

        let step = StepResponse {
            provider: "recording".into(),
            model: request.model.clone(),
            ..StepResponse::default()
        };
        if requests.len() <= self.calls {
            StepResponse {
                tool_calls: vec![ToolCall::new(
                    format!("call_{}", requests.len()),
                    "fixed_number",
                    json!({}),
                )],
                finish_reason: FinishReason::ToolCalls,
                ..step
            }
        } else {
            StepResponse {
                text: "Done.".into(),
                ..step
            }
        }
    }
}

impl Provider for Recording {
    fn name(&self) -> &str {
        "recording"
    }

    fn driver(&self) -> &str {
        "recording"
    }

    fn default_text_model(&self) -> &str {
        "recording-1"
    }
}

impl GeneratesText for Recording {
    fn generate<'a>(
        &'a self,
        request: &'a TextRequest,
    ) -> BoxFuture<'a, laravel_ai::Result<StepResponse>> {
        Box::pin(async move { Ok(self.answer(request)) })
    }

    fn stream<'a>(
        &'a self,
        request: &'a TextRequest,
    ) -> BoxFuture<'a, laravel_ai::Result<StepStream>> {
        Box::pin(async move {
            let step = self.answer(request);
            let mut chunks = vec![StepChunk::Event(StreamEvent::StreamStart {
                provider: "recording".into(),
                model: step.model.clone(),
            })];
            if !self.break_streams {
                chunks.push(StepChunk::Finished(Box::new(step)));
            }

            Ok(Box::pin(stream::iter(chunks.into_iter().map(Ok))) as StepStream)
        })
    }
}

#[agent(timeout = 15)]
struct Patient;

impl Agent for Patient {
    fn instructions(&self) -> String {
        "You wait.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![fixed_number]
    }
}

#[laravel::test(app = create)]
async fn a_runtime_provider_runs_the_whole_loop_with_its_default_model(
    _app: Application,
) -> laravel::Result<()> {
    let provider = Recording {
        calls: 1,
        ..Recording::default()
    };

    let response = NumberAgent
        .prompt("A number")
        .provider(provider.clone())
        .await?;

    assert_eq!(response.text(), "Done.");
    assert_eq!(response.provider(), "recording");
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].model, "recording-1");
    assert_eq!(requests[0].tools[0].name, "fixed_number");
    assert_eq!(requests[1].messages.len(), 3);

    Ok(())
}

#[laravel::test(app = create)]
async fn the_timeout_is_sixty_seconds_unless_the_agent_or_the_prompt_says_otherwise(
    _app: Application,
) -> laravel::Result<()> {
    let runs: Vec<Recording> = (0..4)
        .map(|_| Recording {
            calls: 1,
            ..Recording::default()
        })
        .collect();

    NumberAgent
        .prompt("A number")
        .provider(runs[0].clone())
        .await?;
    Patient.prompt("A number").provider(runs[1].clone()).await?;
    Patient
        .prompt("A number")
        .provider(runs[2].clone())
        .timeout(Duration::from_secs(5))
        .await?;
    collect(
        Patient
            .prompt("A number")
            .provider(runs[3].clone())
            .timeout(30.seconds())
            .stream()
            .await?,
    )
    .await;

    let timeouts: Vec<u64> = runs
        .iter()
        .flat_map(Recording::requests)
        .map(|request| request.timeout.as_secs())
        .collect();
    // Each run's two steps wait the same...
    assert_eq!(timeouts, [60, 60, 15, 15, 5, 5, 30, 30]);

    Ok(())
}

#[laravel::test(app = create)]
async fn a_stream_that_ends_before_its_step_finishes_fails(
    _app: Application,
) -> laravel::Result<()> {
    let provider = Recording {
        break_streams: true,
        ..Recording::default()
    };

    let results: Vec<_> = laravel::stream::StreamExt::collect::<Vec<_>>(
        Assistant.prompt("Hi").provider(provider).stream().await?,
    )
    .await;

    assert!(matches!(
        results.first(),
        Some(Ok(StreamEvent::StreamStart { .. }))
    ));
    assert!(
        matches!(results.last(), Some(Err(Error::Provider { kind, .. })) if kind == "incomplete_stream")
    );

    Ok(())
}

#[agent(max_steps = 0)]
struct NoSteps;

impl Agent for NoSteps {
    fn instructions(&self) -> String {
        String::new()
    }
}

#[laravel::test(app = create)]
async fn a_run_always_sends_at_least_one_step(_app: Application) -> laravel::Result<()> {
    let provider = Recording::default();

    NoSteps.prompt("Hi").provider(provider.clone()).await?;

    assert_eq!(provider.requests().len(), 1);

    Ok(())
}
