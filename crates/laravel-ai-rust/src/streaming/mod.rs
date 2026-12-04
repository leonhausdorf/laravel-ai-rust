//! Streaming an agent's answer as it's written, and sending it to a browser.

mod ag_ui;
mod vercel;

use std::pin::Pin;
use std::task::{Context, Poll};

use futures_util::stream::{BoxStream, Stream, StreamExt};
use laravel::http::Json;
use laravel::http::sse::{Event, EventStream};
use serde::Serialize;
use serde_json::Value;

use crate::error::{Result, report};
use crate::messages::{ToolCall, ToolResult};
use crate::response::{Citation, FinishReason};
use crate::usage::Usage;

/// What happens while an agent's answer streams.
///
/// A run streams a [`StreamStart`](Self::StreamStart) for each step it sends, the step's text,
/// reasoning and tool calls, a [`ToolResult`](Self::ToolResult) for each tool it runs, and a
/// single [`StreamEnd`](Self::StreamEnd) once it's done.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    /// A step began.
    StreamStart {
        provider: String,
        model: String,
    },

    /// The model began writing the step's text, which is one message however many parts it has.
    TextStart {
        message_id: String,
    },
    TextDelta {
        message_id: String,
        delta: String,
    },
    TextEnd {
        message_id: String,
    },

    /// The model began reasoning.
    ReasoningStart {
        reasoning_id: String,
    },
    ReasoningDelta {
        reasoning_id: String,
        delta: String,
    },
    ReasoningEnd {
        reasoning_id: String,
    },

    /// The model began writing a tool call's input.
    ToolInputStart {
        tool_id: String,
        tool_name: String,
    },
    /// A part of a tool call's input, a fragment of JSON.
    ToolInputDelta {
        tool_id: String,
        delta: String,
    },
    /// A tool call's input never completed, such as when the answer reached its token limit, so
    /// the tool didn't run.
    ToolInputError {
        tool_id: String,
        tool_name: String,
        input: String,
        error: String,
    },

    /// The model called a tool, with its whole input.
    ToolCall(ToolCall),
    /// A tool ran, or failed.
    ToolResult(ToolResult),

    /// The text cited a source.
    Citation {
        message_id: String,
        citation: Citation,
    },

    /// A tool the provider runs itself, such as its web search, started, finished, or returned.
    ProviderTool {
        provider: String,
        item_id: String,
        /// The provider's name for the event, such as `server_tool_use`.
        kind: String,
        status: ProviderToolStatus,
        data: Value,
    },

    /// The provider reported an error within the stream, which ends the run.
    Error {
        /// The provider's name for the error, such as `overloaded_error`.
        kind: String,
        message: String,
        /// The tokens the step had used when it failed, if the provider said.
        usage: Option<Usage>,
    },

    /// The run ended.
    StreamEnd {
        reason: FinishReason,
        usage: Usage,
    },
}

/// Where a provider's own tool stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderToolStatus {
    Started,
    Completed,
    ResultReceived,
}

/// An agent's answer as it streams: a `Stream` of [`StreamEvent`]s.
///
/// Return it to a browser with [`into_ag_ui`](Self::into_ag_ui) or
/// [`into_vercel`](Self::into_vercel), or read its events yourself.
#[must_use = "a stream does nothing unless it's read or returned as a response"]
pub struct AgentStream {
    invocation_id: String,
    events: BoxStream<'static, Result<StreamEvent>>,
}

impl AgentStream {
    pub(crate) fn new(
        invocation_id: String,
        events: BoxStream<'static, Result<StreamEvent>>,
    ) -> Self {
        Self {
            invocation_id,
            events,
        }
    }

    /// The ID of the run, which its events share.
    #[must_use]
    pub fn invocation_id(&self) -> &str {
        &self.invocation_id
    }

    /// A response that streams the answer as [AG-UI](https://docs.ag-ui.com) events, which
    /// `@laravel/converse-vue` and other AG-UI clients read.
    pub fn into_ag_ui(self) -> EventStream {
        let run_id = self.invocation_id.clone();

        respond(
            self,
            ag_ui::AgUi::new(laravel::str::uuid7().to_string(), run_id),
        )
    }

    /// A response that streams the answer in the Vercel AI SDK's UI message stream protocol,
    /// which its `useChat` reads.
    pub fn into_vercel(self) -> EventStream {
        let message_id = self.invocation_id.clone();

        respond(self, vercel::Vercel::new(message_id))
            .with_header("x-vercel-ai-ui-message-stream", "v1")
    }
}

impl Stream for AgentStream {
    type Item = Result<StreamEvent>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.events.poll_next_unpin(context)
    }
}

impl std::fmt::Debug for AgentStream {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AgentStream")
            .field("invocation_id", &self.invocation_id)
            .finish_non_exhaustive()
    }
}

/// A wire protocol for streamed answers: the parts each event becomes.
trait Protocol: Send + 'static {
    fn event(&mut self, event: StreamEvent) -> Vec<Value>;

    /// The parts that close a stream that ran to its end.
    fn finish(&mut self) -> Vec<Value>;

    /// The parts that close a stream that failed, without the failure's details.
    fn fail(&mut self) -> Vec<Value>;

    /// Whether the stream already told the client about an error.
    fn errored(&self) -> bool;

    /// The text sent after everything else, if the protocol has one.
    fn terminator(&self) -> Option<&'static str> {
        None
    }
}

fn respond(mut events: AgentStream, mut protocol: impl Protocol) -> EventStream {
    EventStream::channel(async move |sender| {
        let mut parts = Vec::new();

        loop {
            match events.next().await {
                Some(Ok(event)) => parts.extend(protocol.event(event)),
                Some(Err(error)) => {
                    // A provider's error the stream already carried isn't a failure of the application...
                    if !protocol.errored() {
                        report(error);
                        parts.extend(protocol.fail());
                    }
                    break;
                }
                None => {
                    parts.extend(protocol.finish());
                    break;
                }
            }

            for part in parts.drain(..) {
                sender.send(Event::message(Json(part))).await?;
            }
        }

        for part in parts {
            sender.send(Event::message(Json(part))).await?;
        }
        if let Some(terminator) = protocol.terminator() {
            sender.send(Event::message(terminator)).await?;
        }

        Ok(())
    })
    .without_end_event()
    .with_header("cache-control", "no-cache, no-transform")
}
