use std::future::IntoFuture;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use laravel::time::ExactDuration;

use crate::agent::Agent;
use crate::error::Result;
use crate::fake::{self, FakeProvider, RecordedPrompt};
use crate::messages::Message;
use crate::provider::{self, ProviderChoice, TextRequest, ToolDefinition};
use crate::response::AgentResponse;
use crate::run::Run;
use crate::streaming::AgentStream;
use crate::tools::Tools;

/// How long a prompt waits for the provider unless the agent or the prompt says otherwise.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// A prompt about to be sent. Await it for the whole response, or [`stream`](Self::stream) it.
#[must_use = "a prompt does nothing until it's awaited or streamed"]
pub struct PendingPrompt<A> {
    agent: A,
    prompt: String,
    provider: Option<ProviderChoice>,
    model: Option<String>,
    timeout: Option<ExactDuration>,
    tools: Option<Tools>,
    messages: Vec<Message>,
}

impl<A: Agent> PendingPrompt<A> {
    pub(crate) fn new(agent: A, prompt: String) -> Self {
        Self {
            agent,
            prompt,
            provider: None,
            model: None,
            timeout: None,
            tools: None,
            messages: Vec::new(),
        }
    }

    /// Send the prompt to this provider: a configured one by name, such as `"anthropic"`, or one
    /// built at runtime, such as `Anthropic::with_key(&tenant.key)`.
    pub fn provider(mut self, provider: impl Into<ProviderChoice>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    /// Use this model instead of the agent's.
    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Wait this long for the provider, such as `30.seconds()`, instead of the agent's timeout.
    pub fn timeout(mut self, timeout: impl Into<ExactDuration>) -> Self {
        self.timeout = Some(timeout.into());
        self
    }

    /// Offer these tools instead of the agent's.
    pub fn with_tools(mut self, tools: Tools) -> Self {
        self.tools = Some(tools);
        self
    }

    /// Send these messages ahead of the agent's own and the prompt, such as a conversation the
    /// browser kept.
    pub fn with_messages(mut self, messages: impl IntoIterator<Item = Message>) -> Self {
        self.messages.extend(messages);
        self
    }

    /// Stream the response as it's written.
    ///
    /// # Errors
    ///
    /// Fails before streaming when the provider isn't configured. Everything later arrives as
    /// an error in the stream.
    pub async fn stream(self) -> Result<AgentStream> {
        Ok(self.prepare().await?.stream())
    }

    async fn prepare(self) -> Result<Run> {
        let Self {
            agent,
            prompt,
            provider,
            model,
            timeout,
            tools,
            mut messages,
        } = self;
        let settings = agent.settings();

        let mut provider = provider::resolve(provider, settings.provider.as_deref())?;
        let model = model
            .or(settings.model)
            .unwrap_or_else(|| provider.default_text_model().to_owned());

        if let Some(fake) = fake::active::<A>().await {
            fake.record(RecordedPrompt {
                prompt: prompt.clone(),
                provider: provider.name().to_owned(),
                model: model.clone(),
            });
            provider = Arc::new(FakeProvider {
                fake,
                name: provider.name().to_owned(),
                driver: provider.driver().to_owned(),
                default_model: provider.default_text_model().to_owned(),
            });
        }

        let tools = tools.unwrap_or_else(|| agent.tools());
        messages.extend(agent.messages());
        messages.push(Message::user(prompt.clone()));

        let max_steps = match settings.max_steps {
            Some(max_steps) => max_steps.max(1),
            None => derived_max_steps(tools.len()) + u32::from(settings.repair_tool_calls),
        };

        let request = TextRequest {
            model,
            instructions: agent.instructions(),
            messages,
            tools: tools
                .iter()
                .map(|tool| ToolDefinition {
                    name: tool.name().to_owned(),
                    description: tool.description().to_owned(),
                    input_schema: tool.input_schema(),
                })
                .collect(),
            max_tokens: settings.max_tokens,
            temperature: settings.temperature,
            top_p: settings.top_p,
            cache_instructions: settings.cache_instructions,
            cache_tool_definitions: settings.cache_tool_definitions,
            provider_options: agent.provider_options(provider.driver()),
            timeout: timeout
                .or(settings.timeout.map(ExactDuration::from))
                .unwrap_or(ExactDuration::from(DEFAULT_TIMEOUT)),
        };

        Ok(Run {
            invocation_id: laravel::str::uuid7().to_string(),
            agent: std::any::type_name::<A>(),
            prompt,
            provider,
            request,
            tools,
            max_steps,
            repair_tool_calls: settings.repair_tool_calls,
        })
    }
}

impl<A: Agent> IntoFuture for PendingPrompt<A> {
    type Output = Result<AgentResponse>;
    type IntoFuture = BoxFuture<'static, Result<AgentResponse>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move { self.prepare().await?.generate().await })
    }
}

/// One and a half steps per tool, up to 25, or 5 without tools.
fn derived_max_steps(tools: usize) -> u32 {
    if tools == 0 {
        return 5;
    }

    let steps = (tools * 3).div_ceil(2).min(25);

    u32::try_from(steps).unwrap_or(25)
}

#[cfg(test)]
mod tests {
    use super::derived_max_steps;

    #[test]
    fn the_step_budget_grows_with_the_tools() {
        assert_eq!(derived_max_steps(0), 5);
        assert_eq!(derived_max_steps(1), 2);
        assert_eq!(derived_max_steps(3), 5);
        assert_eq!(derived_max_steps(100), 25);
    }
}
