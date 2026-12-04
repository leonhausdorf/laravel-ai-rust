use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One message of a conversation, given to an agent as context or produced by its run.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// What the user wrote.
    User(String),
    /// What the model answered, with the tools it called.
    Assistant(AssistantMessage),
    /// The results of the tools the previous assistant message called.
    ToolResults(Vec<ToolResult>),
}

impl Message {
    /// A message the user wrote.
    pub fn user(text: impl Into<String>) -> Self {
        Self::User(text.into())
    }

    /// An answer of the model, without tool calls.
    pub fn assistant(text: impl Into<String>) -> Self {
        Self::Assistant(AssistantMessage {
            text: text.into(),
            ..AssistantMessage::default()
        })
    }
}

/// An answer of the model.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AssistantMessage {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    /// The answer exactly as one provider sent it, so a follow-up request to that provider
    /// repeats it verbatim, with its reasoning signatures and the order of its parts.
    pub replay: Option<Replay>,
}

/// A provider's own form of an answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Replay {
    /// The driver that wrote it, such as `anthropic`. Other drivers rebuild the answer instead.
    pub driver: String,
    pub content: Value,
}

/// A tool the model asked to run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// The arguments the model wrote, usually a JSON object.
    pub arguments: Value,
}

impl ToolCall {
    pub fn new(id: impl Into<String>, name: impl Into<String>, arguments: Value) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            arguments,
        }
    }
}

/// What running a tool call returned to the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolResult {
    /// The ID of the tool call this result answers.
    pub id: String,
    pub name: String,
    pub arguments: Value,
    pub result: String,
    /// Whether the call failed, in which case `result` explains why.
    pub failed: bool,
}

impl ToolResult {
    /// The reason the call failed, or `None` when it succeeded.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.failed.then_some(self.result.as_str())
    }

    pub(crate) fn answering(call: &ToolCall, result: impl Into<String>, failed: bool) -> Self {
        Self {
            id: call.id.clone(),
            name: call.name.clone(),
            arguments: call.arguments.clone(),
            result: result.into(),
            failed,
        }
    }
}
