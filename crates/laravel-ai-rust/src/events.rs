//! The events an agent's run dispatches. Listen for them with `#[listener]`, such as to record
//! the tokens each prompt used:
//!
//! ```ignore
//! #[listener]
//! async fn record_usage(event: Event<AgentPrompted>) -> laravel::Result<()> {
//!     let usage = event.response.usage();
//!     // ...
//!     Ok(())
//! }
//! ```
//!
//! Every event of a run carries the run's `invocation_id`. When a listener fails, the run fails
//! with its error.

use std::sync::Arc;
use std::time::Duration;

use laravel::event::Event;
use serde_json::Value;

use crate::error::Error;
use crate::messages::Message;
use crate::provider::StepResponse;
use crate::response::AgentResponse;

/// An agent is about to be prompted.
#[derive(Debug, Clone, Event)]
pub struct PromptingAgent {
    pub invocation_id: String,
    /// The agent's type, such as `app::agents::TicketAssistant`.
    pub agent: &'static str,
    pub prompt: String,
    pub provider: String,
    pub model: String,
}

/// An agent answered a prompt.
#[derive(Debug, Clone, Event)]
pub struct AgentPrompted {
    pub invocation_id: String,
    pub agent: &'static str,
    pub prompt: String,
    pub response: Arc<AgentResponse>,
}

/// An agent is about to stream its answer to a prompt.
#[derive(Debug, Clone, Event)]
pub struct StreamingAgent {
    pub invocation_id: String,
    pub agent: &'static str,
    pub prompt: String,
    pub provider: String,
    pub model: String,
}

/// An agent finished streaming its answer. The response holds what the stream carried.
#[derive(Debug, Clone, Event)]
pub struct AgentStreamed {
    pub invocation_id: String,
    pub agent: &'static str,
    pub prompt: String,
    pub response: Arc<AgentResponse>,
}

/// A prompt failed, whether it streamed or not.
#[derive(Debug, Clone, Event)]
pub struct AgentFailed {
    pub invocation_id: String,
    pub agent: &'static str,
    pub prompt: String,
    pub error: Error,
}

/// A step of a run is about to be sent to the provider.
#[derive(Debug, Clone, Event)]
pub struct StartingStep {
    pub invocation_id: String,
    /// The step's number, starting at 0.
    pub step: u32,
    pub agent: &'static str,
    pub provider: String,
    pub model: String,
    /// Whether the run can't send another step after this one.
    pub is_final_step: bool,
    /// The conversation the step sends.
    pub messages: Vec<Message>,
}

/// The provider answered a step.
#[derive(Debug, Clone, Event)]
pub struct StepCompleted {
    pub invocation_id: String,
    pub step: u32,
    pub agent: &'static str,
    pub provider: String,
    pub model: String,
    pub is_final_step: bool,
    pub response: StepResponse,
    pub duration: Duration,
}

/// The provider failed to answer a step.
#[derive(Debug, Clone, Event)]
pub struct StepFailed {
    pub invocation_id: String,
    pub step: u32,
    pub agent: &'static str,
    pub provider: String,
    pub model: String,
    pub is_final_step: bool,
    pub error: Error,
    pub duration: Duration,
}

/// A tool the model called is about to run.
#[derive(Debug, Clone, Event)]
pub struct InvokingTool {
    pub invocation_id: String,
    /// The ID of this tool call's run, which [`ToolInvoked`] or [`ToolFailed`] repeats.
    pub tool_invocation_id: String,
    pub agent: &'static str,
    pub tool: String,
    pub arguments: Value,
}

/// A tool ran. When the model's arguments didn't fit the tool, `result` is what the model
/// reads about it.
#[derive(Debug, Clone, Event)]
pub struct ToolInvoked {
    pub invocation_id: String,
    pub tool_invocation_id: String,
    pub agent: &'static str,
    pub tool: String,
    pub arguments: Value,
    pub result: String,
    pub duration: Duration,
}

/// A tool failed. The run continues, and the model reads that the call failed.
#[derive(Debug, Clone, Event)]
pub struct ToolFailed {
    pub invocation_id: String,
    pub tool_invocation_id: String,
    pub agent: &'static str,
    pub tool: String,
    pub arguments: Value,
    pub error: laravel::Error,
    pub duration: Duration,
}
