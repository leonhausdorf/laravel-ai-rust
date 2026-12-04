use std::fmt;

use laravel::http::client;
use serde::{Deserialize, Serialize};

use crate::messages::{Message, ToolCall, ToolResult};
use crate::provider::StepResponse;
use crate::usage::Usage;

/// What an agent answered.
#[derive(Debug, Clone)]
pub struct AgentResponse {
    pub(crate) invocation_id: String,
    pub(crate) text: String,
    pub(crate) usage: Usage,
    pub(crate) provider: String,
    pub(crate) model: String,
    pub(crate) finish_reason: FinishReason,
    pub(crate) steps: Vec<Step>,
    pub(crate) messages: Vec<Message>,
}

impl AgentResponse {
    /// The ID of the run, which its events and stream share.
    #[must_use]
    pub fn invocation_id(&self) -> &str {
        &self.invocation_id
    }

    /// The text of the last step.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The tokens of every step together.
    #[must_use]
    pub fn usage(&self) -> &Usage {
        &self.usage
    }

    #[must_use]
    pub fn provider(&self) -> &str {
        &self.provider
    }

    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Why the last step ended.
    #[must_use]
    pub fn finish_reason(&self) -> FinishReason {
        self.finish_reason
    }

    /// Each request the run sent, in order.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The messages the run added to the conversation: the model's answers and the tools'
    /// results, without the prompt.
    #[must_use]
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// The tools the model called, across every step.
    pub fn tool_calls(&self) -> impl Iterator<Item = &ToolCall> {
        self.steps.iter().flat_map(|step| &step.tool_calls)
    }

    /// What the tools returned, across every step.
    pub fn tool_results(&self) -> impl Iterator<Item = &ToolResult> {
        self.steps.iter().flat_map(|step| &step.tool_results)
    }

    /// The model's reasoning, each step's apart from the next by a blank line.
    #[must_use]
    pub fn reasoning(&self) -> String {
        join_reasoning(self.steps.iter().map(|step| step.reasoning.as_str()))
    }

    /// The sources the answer cited, across every step.
    pub fn citations(&self) -> impl Iterator<Item = &Citation> {
        self.steps.iter().flat_map(|step| &step.citations)
    }

    /// The HTTP response of the last step, unless the response streamed.
    #[must_use]
    pub fn raw(&self) -> Option<&client::Response> {
        self.steps.last().and_then(|step| step.raw.as_ref())
    }
}

impl fmt::Display for AgentResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

/// One request of a run and its answer.
#[derive(Debug, Clone)]
pub struct Step {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub tool_results: Vec<ToolResult>,
    pub finish_reason: FinishReason,
    pub usage: Usage,
    pub provider: String,
    pub model: String,
    pub reasoning: String,
    pub citations: Vec<Citation>,
    /// The step's HTTP response, unless it streamed.
    pub raw: Option<client::Response>,
}

impl From<StepResponse> for Step {
    fn from(response: StepResponse) -> Self {
        Self {
            text: response.text,
            tool_calls: response.tool_calls,
            tool_results: Vec::new(),
            finish_reason: response.finish_reason,
            usage: response.usage,
            provider: response.provider,
            model: response.model,
            reasoning: response.reasoning,
            citations: response.citations,
            raw: response.raw,
        }
    }
}

/// Why a step ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    /// The model finished its answer.
    #[default]
    Stop,
    /// The model called tools and waits for their results.
    ToolCalls,
    /// The provider paused a long turn, and the next step continues it.
    Continue,
    /// The answer reached the token limit.
    Length,
    /// The provider refused to answer.
    ContentFilter,
    Error,
    Cancelled,
    Unknown,
}

impl FinishReason {
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::ToolCalls => "tool_calls",
            Self::Continue => "continue",
            Self::Length => "length",
            Self::ContentFilter => "content_filter",
            Self::Error => "error",
            Self::Cancelled => "cancelled",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for FinishReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A web page the answer cited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub url: String,
    pub title: Option<String>,
}

/// Joins reasoning blocks with a blank line, leaving out those without text.
pub(crate) fn join_reasoning<'a>(blocks: impl Iterator<Item = &'a str>) -> String {
    blocks
        .filter(|block| !block.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasoning_blocks_are_separated_by_a_blank_line_and_empty_ones_dropped() {
        let joined = join_reasoning(["First thought.", "  ", "", "Second thought."].into_iter());

        assert_eq!(joined, "First thought.\n\nSecond thought.");
    }

    #[test]
    fn finish_reasons_serialize_in_snake_case() {
        assert_eq!(
            serde_json::to_value(FinishReason::ToolCalls).unwrap(),
            "tool_calls"
        );
        assert_eq!(FinishReason::ContentFilter.as_str(), "content_filter");
    }
}
