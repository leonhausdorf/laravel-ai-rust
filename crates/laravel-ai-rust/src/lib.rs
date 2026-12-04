//! Agents, tools and streaming for [Laravel for Rust](https://laravel.com/rust), a community
//! port of the [Laravel AI SDK](https://laravel.com/php/docs/ai-sdk).
//!
//! Register the service provider, and configure a provider in `.env`, such as
//! `ANTHROPIC_API_KEY` with the `anthropic` feature:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(laravel_ai::AiServiceProvider);
//! })
//! ```
//!
//! An agent is a struct marked [`#[agent]`](agent) that implements [`Agent`]. Prompt it, and
//! await the response or stream it:
//!
//! ```ignore
//! use laravel_ai::prelude::*;
//!
//! #[agent(max_steps = 8, cache_instructions)]
//! pub struct TicketAssistant {
//!     pub ticket: Ticket,
//! }
//!
//! impl Agent for TicketAssistant {
//!     fn instructions(&self) -> String {
//!         format!("You help with the ticket \"{}\".", self.ticket.subject)
//!     }
//!
//!     fn tools(&self) -> Tools {
//!         tools![find_contact]
//!     }
//! }
//!
//! let response = TicketAssistant { ticket }.prompt("Summarize the ticket.").await?;
//! let summary = response.text();
//!
//! let stream = TicketAssistant { ticket }.prompt("Summarize the ticket.").stream().await?;
//! Ok(stream.into_ag_ui())
//! ```

extern crate self as laravel_ai;

mod agent;
#[cfg(feature = "anthropic")]
pub mod anthropic;
mod config;
mod error;
pub mod events;
mod fake;
mod messages;
mod prompt;
pub mod provider;
mod response;
mod run;
pub mod streaming;
pub mod tools;
mod usage;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

pub use crate::agent::{Agent, CacheTtl, DeclaredSettings, Settings};
#[cfg(feature = "anthropic")]
pub use crate::anthropic::{Anthropic, AnthropicConfig};
pub use crate::config::AiConfig;
pub use crate::error::{Error, Result};
pub use crate::fake::{AgentFake, AgentFakes, FakeResponse, RecordedPrompt};
pub use crate::messages::{AssistantMessage, Message, Replay, ToolCall, ToolResult};
pub use crate::prompt::PendingPrompt;
pub use crate::provider::{GeneratesText, Provider, ProviderChoice};
pub use crate::response::{AgentResponse, Citation, FinishReason, Step};
pub use crate::streaming::{AgentStream, StreamEvent};
pub use crate::tools::{Tool, ToolError, Tools};
pub use crate::usage::Usage;
/// Declares a struct as an agent and sets its defaults.
///
/// `#[agent(model = "..", provider = "..", max_steps = 8, max_tokens = 4096, temperature = 0.2,
/// top_p = 0.9, timeout = 30, cache_instructions, cache_tool_definitions = "1h",
/// repair_tool_calls)]`. Every setting is optional, and `timeout` counts seconds. See
/// [`Settings`].
pub use laravel_ai_rust_macros::agent;
/// Turns an async function into a [`Tool`]. See [`tools`] for an example.
pub use laravel_ai_rust_macros::tool;

/// What the macros' expansions need, so applications don't depend on it themselves.
#[doc(hidden)]
pub mod __private {
    pub use futures_util::future::BoxFuture;
    pub use serde_json;
}

/// The types most code that prompts agents uses: `use laravel_ai::prelude::*;`.
pub mod prelude {
    pub use laravel::container::Inject;
    pub use schemars::JsonSchema;
    pub use serde::Deserialize;

    #[cfg(feature = "anthropic")]
    pub use crate::Anthropic;
    pub use crate::{
        Agent, AgentResponse, AgentStream, FakeResponse, Message, StreamEvent, ToolCall, Tools,
        agent, tool, tools,
    };
}

/// Registers the AI configuration and the agents' fakes with the application.
pub struct AiServiceProvider;

impl ServiceProvider for AiServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.instance(AgentFakes::default());
    }
}
