//! Providers, the AI services agents run on, and what a driver implements for one.
//!
//! Each capability is a trait of its own, so a provider implements only what its service can
//! do, and asking one for a capability it lacks doesn't compile.

use std::fmt;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use futures_util::stream::BoxStream;
use laravel::http::client;
use laravel::time::ExactDuration;
use serde_json::{Map, Value};

use crate::agent::CacheTtl;
use crate::config::AiConfig;
use crate::error::{Error, Result};
use crate::messages::{Message, Replay, ToolCall};
use crate::response::{Citation, FinishReason};
use crate::streaming::StreamEvent;
use crate::usage::Usage;

/// An AI service and the account to use it with.
pub trait Provider: Send + Sync + 'static {
    /// The name responses and events report, such as `anthropic`.
    fn name(&self) -> &str;

    /// The API the provider speaks, such as `anthropic`. It picks the agent's provider options.
    fn driver(&self) -> &str;

    /// The model an agent uses unless it names one.
    fn default_text_model(&self) -> &str;
}

/// A provider whose models write text and call tools.
///
/// The agent runs the loop: it sends one step at a time, runs the tools the model calls, and
/// sends the next step with their results.
pub trait GeneratesText: Provider {
    /// Send one step and wait for the whole answer.
    fn generate<'a>(&'a self, request: &'a TextRequest) -> BoxFuture<'a, Result<StepResponse>>;

    /// Send one step and stream the answer. The stream ends with [`StepChunk::Finished`].
    fn stream<'a>(&'a self, request: &'a TextRequest) -> BoxFuture<'a, Result<StepStream>>;
}

/// A step's answer as it streams.
pub type StepStream = BoxStream<'static, Result<StepChunk>>;

/// A part of a streamed step.
#[derive(Debug)]
pub enum StepChunk {
    Event(StreamEvent),
    /// The whole step, once the provider finished it.
    Finished(Box<StepResponse>),
}

/// One request to a provider: a step of an agent's run.
#[derive(Debug, Clone)]
pub struct TextRequest {
    pub model: String,
    pub instructions: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolDefinition>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub cache_instructions: Option<CacheTtl>,
    pub cache_tool_definitions: Option<CacheTtl>,
    /// Fields the request carries as they are, from the agent's `provider_options`.
    pub provider_options: Map<String, Value>,
    pub timeout: ExactDuration,
}

/// A tool as the model sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// A provider's answer to one step.
#[derive(Debug, Clone, Default)]
pub struct StepResponse {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: FinishReason,
    pub usage: Usage,
    pub provider: String,
    pub model: String,
    pub reasoning: String,
    pub citations: Vec<Citation>,
    /// The answer in the provider's own form, repeated in the next step's request.
    pub replay: Option<Replay>,
    /// The HTTP response, unless the step streamed.
    pub raw: Option<client::Response>,
}

/// The provider a prompt runs on: one configured by name, or one built at runtime, such as
/// `Anthropic::with_key(&tenant.key)`.
#[derive(Clone)]
pub enum ProviderChoice {
    Named(String),
    Instance(Arc<dyn GeneratesText>),
}

impl From<&str> for ProviderChoice {
    fn from(name: &str) -> Self {
        Self::Named(name.to_owned())
    }
}

impl From<String> for ProviderChoice {
    fn from(name: String) -> Self {
        Self::Named(name)
    }
}

impl<P: GeneratesText> From<P> for ProviderChoice {
    fn from(provider: P) -> Self {
        Self::Instance(Arc::new(provider))
    }
}

impl fmt::Debug for ProviderChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Named(name) => formatter.debug_tuple("Named").field(name).finish(),
            Self::Instance(provider) => formatter
                .debug_tuple("Instance")
                .field(&provider.name())
                .finish(),
        }
    }
}

/// The provider a prompt chose, else the agent's, else `AI_DEFAULT_PROVIDER`.
pub(crate) fn resolve(
    chosen: Option<ProviderChoice>,
    agent: Option<&str>,
) -> Result<Arc<dyn GeneratesText>> {
    match chosen {
        Some(ProviderChoice::Instance(provider)) => Ok(provider),
        Some(ProviderChoice::Named(name)) => configured(&name),
        None => match agent {
            Some(name) => configured(name),
            None => configured(&laravel::config().section::<AiConfig>().default_provider),
        },
    }
}

fn configured(name: &str) -> Result<Arc<dyn GeneratesText>> {
    match name {
        #[cfg(feature = "anthropic")]
        "anthropic" => Ok(Arc::new(crate::anthropic::Anthropic::from_config(
            laravel::config().section::<crate::anthropic::AnthropicConfig>(),
        ))),
        _ => Err(Error::UnknownProvider(name.to_owned())),
    }
}
