use std::time::Duration;

use serde_json::{Map, Value};

use crate::fake::{AgentFake, FakeResponse, RecordedPrompt};
use crate::messages::Message;
use crate::prompt::PendingPrompt;
use crate::tools::Tools;

/// An agent: instructions for a model, the tools it may call, and the conversation so far.
///
/// Mark the struct with [`#[agent]`](crate::agent), which sets its defaults, and implement
/// this trait for it:
///
/// ```ignore
/// #[agent(model = "claude-sonnet-5-5", max_steps = 8)]
/// pub struct TicketAssistant {
///     pub ticket: Ticket,
/// }
///
/// impl Agent for TicketAssistant {
///     fn instructions(&self) -> String {
///         format!("You help with the ticket \"{}\".", self.ticket.subject)
///     }
///
///     fn tools(&self) -> Tools {
///         tools![find_contact, set_status]
///     }
/// }
///
/// let response = TicketAssistant { ticket }.prompt("Summarize the ticket.").await?;
/// ```
pub trait Agent: DeclaredSettings + Send + Sync + 'static {
    /// The system instructions the model follows.
    fn instructions(&self) -> String;

    /// The tools the model may call.
    fn tools(&self) -> Tools {
        Tools::new()
    }

    /// The conversation so far, sent ahead of each prompt.
    fn messages(&self) -> Vec<Message> {
        Vec::new()
    }

    /// The agent's settings. Override it to decide them at runtime, such as a model per tenant.
    /// It starts from the settings of `#[agent(..)]`.
    fn settings(&self) -> Settings {
        Self::declared_settings()
    }

    /// Options the request to a provider's API carries as they are, such as
    /// `{"thinking": {"type": "enabled", "budget_tokens": 10000}}` for the `anthropic` driver.
    /// They win over the request's own fields.
    fn provider_options(&self, driver: &str) -> Map<String, Value> {
        let _ = driver;
        Map::new()
    }

    /// Prompt the agent. Await the prompt for the whole response, or call
    /// [`stream`](PendingPrompt::stream) to receive it as it's written.
    fn prompt(self, prompt: impl Into<String>) -> PendingPrompt<Self>
    where
        Self: Sized,
    {
        PendingPrompt::new(self, prompt.into())
    }

    /// Answer this agent's prompts with these responses, in order, instead of calling a
    /// provider, until the returned handle is dropped. Each step of a run takes the next
    /// response, so a [`ToolCall`](crate::ToolCall) runs its tool and the next response answers
    /// after it. Once they run out, prompts get a placeholder answer.
    fn fake<R: Into<FakeResponse>>(responses: impl IntoIterator<Item = R>) -> AgentFake
    where
        Self: Sized,
    {
        AgentFake::sequence::<Self>(responses.into_iter().map(Into::into).collect())
    }

    /// Answer each step of this agent's runs with the response `respond` returns for the prompt.
    fn fake_using<R: Into<FakeResponse>>(
        respond: impl Fn(&RecordedPrompt) -> R + Send + Sync + 'static,
    ) -> AgentFake
    where
        Self: Sized,
    {
        AgentFake::using::<Self>(move |prompt| respond(prompt).into())
    }
}

/// The settings that [`#[agent]`](crate::agent) declares on an agent's struct.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't marked as an agent",
    label = "add `#[agent]` to the struct",
    note = "`#[agent(model = \"..\")]` sets the agent's defaults; `#[agent]` alone keeps the provider's"
)]
pub trait DeclaredSettings {
    fn declared_settings() -> Settings;
}

/// How an agent runs. A setting left `None` falls back to the provider's default.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    /// The configured provider to prompt, such as `anthropic`, instead of `AI_DEFAULT_PROVIDER`.
    pub provider: Option<String>,
    pub model: Option<String>,
    /// How many requests a run may send, counting each round of tool calls. Without it, a run
    /// may take one and a half steps per tool, up to 25, or 5 without tools.
    pub max_steps: Option<u32>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    /// How long to wait for the provider, 60 seconds unless set. A streamed response waits this
    /// long for each part.
    pub timeout: Option<Duration>,
    /// Cache the instructions, so the next requests read them from the provider's cache.
    pub cache_instructions: Option<CacheTtl>,
    /// Cache the tool definitions, so the next requests read them from the provider's cache.
    pub cache_tool_definitions: Option<CacheTtl>,
    /// Tell the model when it calls a tool the agent doesn't have, rather than failing the run.
    pub repair_tool_calls: bool,
}

/// How long a provider keeps a cached part of the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheTtl {
    /// As long as the provider keeps it unless asked otherwise, five minutes for Anthropic.
    ProviderDefault,
    FiveMinutes,
    OneHour,
}
