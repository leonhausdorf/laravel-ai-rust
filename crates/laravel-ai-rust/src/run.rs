//! An agent's run: it sends a step, runs the tools the model calls, and sends the next step with
//! their results, until the model answers without calling a tool or the run is out of steps.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use futures_util::stream::{BoxStream, StreamExt};
use laravel::stream::{stream, try_stream};

use crate::error::{Error, Result, report};
use crate::events::{
    AgentFailed, AgentPrompted, AgentStreamed, InvokingTool, PromptingAgent, StartingStep,
    StepCompleted, StepFailed, StreamingAgent, ToolFailed, ToolInvoked,
};
use crate::messages::{AssistantMessage, Message, ToolCall, ToolResult};
use crate::provider::{GeneratesText, StepChunk, StepResponse, TextRequest};
use crate::response::{AgentResponse, FinishReason, Step};
use crate::streaming::{AgentStream, StreamEvent};
use crate::tools::{ToolError, Tools};

pub(crate) struct Run {
    pub(crate) invocation_id: String,
    pub(crate) agent: &'static str,
    pub(crate) prompt: String,
    pub(crate) provider: Arc<dyn GeneratesText>,
    /// The first step's request. Each later step sends the conversation so far instead.
    pub(crate) request: TextRequest,
    pub(crate) tools: Tools,
    pub(crate) max_steps: u32,
    pub(crate) repair_tool_calls: bool,
}

/// What the run streams internally: the events, then the response they add up to.
enum Streamed {
    Event(StreamEvent),
    Done(AgentResponse),
}

impl Run {
    pub(crate) async fn generate(self) -> Result<AgentResponse> {
        let outcome = async {
            dispatch(PromptingAgent {
                invocation_id: self.invocation_id.clone(),
                agent: self.agent,
                prompt: self.prompt.clone(),
                provider: self.provider.name().to_owned(),
                model: self.request.model.clone(),
            })
            .await?;

            self.steps().await
        }
        .await;

        match outcome {
            Ok(response) => {
                let response = Arc::new(response);
                dispatch(AgentPrompted {
                    invocation_id: self.invocation_id.clone(),
                    agent: self.agent,
                    prompt: self.prompt.clone(),
                    response: Arc::clone(&response),
                })
                .await?;

                Ok(Arc::unwrap_or_clone(response))
            }
            Err(error) => Err(self.failed(error).await),
        }
    }

    async fn steps(&self) -> Result<AgentResponse> {
        let mut messages = self.request.messages.clone();
        let mut added = Vec::new();
        let mut steps = Vec::new();

        for number in 0..self.max_steps {
            let is_final_step = number + 1 >= self.max_steps;
            let request = self.request_with(&messages);

            self.starting_step(number, is_final_step, &request).await?;
            let started = Instant::now();

            let response = match self.provider.generate(&request).await {
                Ok(response) => response,
                Err(error) => {
                    return Err(self
                        .step_failed(number, is_final_step, error, started)
                        .await);
                }
            };

            self.step_completed(number, is_final_step, &response, started)
                .await?;

            let tool_results = self.run_tools(&response, is_final_step).await?;
            let step = self.record(response, tool_results, &mut messages, &mut added);
            let continues =
                !step.tool_results.is_empty() || step.finish_reason == FinishReason::Continue;
            steps.push(step);

            if !continues {
                break;
            }
        }

        Ok(self.response(steps, added))
    }

    pub(crate) fn stream(self) -> AgentStream {
        let run = Arc::new(self);
        let invocation_id = run.invocation_id.clone();

        let events = stream! {
            let mut streamed = Arc::clone(&run).streamed_steps();

            while let Some(item) = streamed.next().await {
                match item {
                    Ok(Streamed::Event(event)) => yield Ok(event),
                    Ok(Streamed::Done(response)) => {
                        let streamed = dispatch(AgentStreamed {
                            invocation_id: run.invocation_id.clone(),
                            agent: run.agent,
                            prompt: run.prompt.clone(),
                            response: Arc::new(response),
                        })
                        .await;

                        if let Err(error) = streamed {
                            yield Err(error);
                        }
                    }
                    Err(error) => {
                        yield Err(run.failed(error).await);
                        break;
                    }
                }
            }
        };

        AgentStream::new(invocation_id, Box::pin(events))
    }

    fn streamed_steps(self: Arc<Self>) -> BoxStream<'static, Result<Streamed>> {
        Box::pin(try_stream! {
            dispatch(StreamingAgent {
                invocation_id: self.invocation_id.clone(),
                agent: self.agent,
                prompt: self.prompt.clone(),
                provider: self.provider.name().to_owned(),
                model: self.request.model.clone(),
            })
            .await?;

            let mut messages = self.request.messages.clone();
            let mut added = Vec::new();
            let mut steps = Vec::new();

            for number in 0..self.max_steps {
                let is_final_step = number + 1 >= self.max_steps;
                let request = self.request_with(&messages);

                self.starting_step(number, is_final_step, &request).await?;
                let started = Instant::now();

                let mut chunks = match self.provider.stream(&request).await {
                    Ok(chunks) => chunks,
                    Err(error) => Err(self.step_failed(number, is_final_step, error, started).await)?,
                };

                let mut finished = None;
                let mut unfinished_inputs: HashMap<String, (String, String)> = HashMap::new();

                while let Some(chunk) = chunks.next().await {
                    let chunk = match chunk {
                        Ok(chunk) => chunk,
                        Err(error) => Err(self.step_failed(number, is_final_step, error, started).await)?,
                    };

                    match chunk {
                        StepChunk::Event(event) => {
                            track_tool_input(&mut unfinished_inputs, &event);
                            yield Streamed::Event(event);
                        }
                        StepChunk::Finished(response) => finished = Some(*response),
                    }
                }

                let Some(response) = finished else {
                    let error = Error::Provider {
                        provider: self.provider.name().to_owned(),
                        kind: "incomplete_stream".to_owned(),
                        message: "the stream ended before the step finished".to_owned(),
                    };
                    Err(self.step_failed(number, is_final_step, error, started).await)?;
                    break;
                };

                // A tool call whose input never completed, such as one cut off by the token limit, can't run...
                for (tool_id, (tool_name, input)) in unfinished_inputs {
                    yield Streamed::Event(StreamEvent::ToolInputError {
                        tool_id,
                        tool_name,
                        input,
                        error: "This tool call was not executed because its input did not complete.".to_owned(),
                    });
                }

                self.step_completed(number, is_final_step, &response, started).await?;

                let tool_results = self.run_tools(&response, is_final_step).await?;
                for result in &tool_results {
                    yield Streamed::Event(StreamEvent::ToolResult(result.clone()));
                }

                let step = self.record(response, tool_results, &mut messages, &mut added);
                let continues = !step.tool_results.is_empty() || step.finish_reason == FinishReason::Continue;
                steps.push(step);

                if !continues {
                    break;
                }
            }

            let response = self.response(steps, added);

            yield Streamed::Event(StreamEvent::StreamEnd {
                reason: response.finish_reason,
                usage: response.usage,
            });
            yield Streamed::Done(response);
        })
    }

    fn request_with(&self, messages: &[Message]) -> TextRequest {
        TextRequest {
            messages: messages.to_vec(),
            ..self.request.clone()
        }
    }

    /// Adds the step's answer and its tools' results to the conversation, and keeps the step.
    fn record(
        &self,
        response: StepResponse,
        tool_results: Vec<ToolResult>,
        messages: &mut Vec<Message>,
        added: &mut Vec<Message>,
    ) -> Step {
        let answer = Message::Assistant(AssistantMessage {
            text: response.text.clone(),
            tool_calls: response.tool_calls.clone(),
            replay: response.replay.clone(),
        });
        messages.push(answer.clone());
        added.push(answer);

        if !tool_results.is_empty() {
            let results = Message::ToolResults(tool_results.clone());
            messages.push(results.clone());
            added.push(results);
        }

        Step {
            tool_results,
            ..Step::from(response)
        }
    }

    fn response(&self, steps: Vec<Step>, messages: Vec<Message>) -> AgentResponse {
        let usage = steps
            .iter()
            .fold(Default::default(), |usage, step| usage + step.usage);
        let last = steps.last();

        AgentResponse {
            invocation_id: self.invocation_id.clone(),
            text: last.map(|step| step.text.clone()).unwrap_or_default(),
            usage,
            provider: last.map_or_else(
                || self.provider.name().to_owned(),
                |step| step.provider.clone(),
            ),
            model: last.map_or_else(|| self.request.model.clone(), |step| step.model.clone()),
            finish_reason: last.map_or(FinishReason::Stop, |step| step.finish_reason),
            steps,
            messages,
        }
    }

    async fn run_tools(
        &self,
        response: &StepResponse,
        is_final_step: bool,
    ) -> Result<Vec<ToolResult>> {
        if response.finish_reason != FinishReason::ToolCalls {
            return Ok(Vec::new());
        }

        let mut results = Vec::with_capacity(response.tool_calls.len());
        for call in &response.tool_calls {
            results.push(self.run_tool(call, is_final_step).await?);
        }

        Ok(results)
    }

    async fn run_tool(&self, call: &ToolCall, is_final_step: bool) -> Result<ToolResult> {
        let exhausted = || {
            ToolResult::answering(
                call,
                "The agent reached its maximum number of steps without running this tool call.",
                true,
            )
        };

        let Some(tool) = self.tools.find(&call.name) else {
            if self.repair_tool_calls {
                let missing = format!(
                    "Tool '{}' does not exist. Available tools: {}.",
                    call.name,
                    self.tools.names()
                );

                return Ok(ToolResult::answering(call, missing, true));
            }
            if is_final_step {
                return Ok(exhausted());
            }

            return Err(Error::NoSuchTool(call.name.clone()));
        };

        if is_final_step {
            return Ok(exhausted());
        }

        let tool_invocation_id = laravel::str::uuid7().to_string();
        dispatch(InvokingTool {
            invocation_id: self.invocation_id.clone(),
            tool_invocation_id: tool_invocation_id.clone(),
            agent: self.agent,
            tool: call.name.clone(),
            arguments: call.arguments.clone(),
        })
        .await?;

        let started = Instant::now();
        let outcome = tool.invoke(call.arguments.clone()).await;
        let duration = started.elapsed();

        // Only the tool itself fails a tool call, so a failing listener fails the run instead...
        match outcome {
            Ok(result) => {
                dispatch(ToolInvoked {
                    invocation_id: self.invocation_id.clone(),
                    tool_invocation_id,
                    agent: self.agent,
                    tool: call.name.clone(),
                    arguments: call.arguments.clone(),
                    result: result.clone(),
                    duration,
                })
                .await?;

                Ok(ToolResult::answering(call, result, false))
            }
            Err(invalid @ ToolError::InvalidArguments(_)) => {
                let result = invalid.to_string();
                dispatch(ToolInvoked {
                    invocation_id: self.invocation_id.clone(),
                    tool_invocation_id,
                    agent: self.agent,
                    tool: call.name.clone(),
                    arguments: call.arguments.clone(),
                    result: result.clone(),
                    duration,
                })
                .await?;

                Ok(ToolResult::answering(call, result, true))
            }
            Err(ToolError::Failed(error)) => {
                dispatch(ToolFailed {
                    invocation_id: self.invocation_id.clone(),
                    tool_invocation_id,
                    agent: self.agent,
                    tool: call.name.clone(),
                    arguments: call.arguments.clone(),
                    error: error.clone(),
                    duration,
                })
                .await?;

                let result = format!("The tool call failed: {error}");
                laravel::report(error);

                Ok(ToolResult::answering(call, result, true))
            }
        }
    }

    async fn starting_step(
        &self,
        number: u32,
        is_final_step: bool,
        request: &TextRequest,
    ) -> Result<()> {
        dispatch(StartingStep {
            invocation_id: self.invocation_id.clone(),
            step: number,
            agent: self.agent,
            provider: self.provider.name().to_owned(),
            model: request.model.clone(),
            is_final_step,
            messages: request.messages.clone(),
        })
        .await
    }

    async fn step_completed(
        &self,
        number: u32,
        is_final_step: bool,
        response: &StepResponse,
        started: Instant,
    ) -> Result<()> {
        dispatch(StepCompleted {
            invocation_id: self.invocation_id.clone(),
            step: number,
            agent: self.agent,
            provider: self.provider.name().to_owned(),
            model: self.request.model.clone(),
            is_final_step,
            response: response.clone(),
            duration: started.elapsed(),
        })
        .await
    }

    /// Reports the failed step, and returns its error.
    async fn step_failed(
        &self,
        number: u32,
        is_final_step: bool,
        error: Error,
        started: Instant,
    ) -> Error {
        let reported = dispatch(StepFailed {
            invocation_id: self.invocation_id.clone(),
            step: number,
            agent: self.agent,
            provider: self.provider.name().to_owned(),
            model: self.request.model.clone(),
            is_final_step,
            error: error.clone(),
            duration: started.elapsed(),
        })
        .await;

        if let Err(listener) = reported {
            report(listener);
        }

        error
    }

    /// Reports the failed run, and returns its error.
    async fn failed(&self, error: Error) -> Error {
        let reported = dispatch(AgentFailed {
            invocation_id: self.invocation_id.clone(),
            agent: self.agent,
            prompt: self.prompt.clone(),
            error: error.clone(),
        })
        .await;

        if let Err(listener) = reported {
            report(listener);
        }

        error
    }
}

/// Keeps the tool calls whose input started streaming but whose call hasn't arrived yet.
fn track_tool_input(inputs: &mut HashMap<String, (String, String)>, event: &StreamEvent) {
    match event {
        StreamEvent::ToolInputStart { tool_id, tool_name } => {
            inputs.insert(tool_id.clone(), (tool_name.clone(), String::new()));
        }
        StreamEvent::ToolInputDelta { tool_id, delta } => {
            if let Some((_, input)) = inputs.get_mut(tool_id) {
                input.push_str(delta);
            }
        }
        StreamEvent::ToolCall(call) => {
            inputs.remove(&call.id);
        }
        _ => {}
    }
}

async fn dispatch<E: Send + Sync + 'static>(event: E) -> Result<()> {
    Ok(laravel::event::dispatch(event).await?)
}
