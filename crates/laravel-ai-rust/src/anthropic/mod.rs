//! The Anthropic driver, which speaks Anthropic's [Messages API](https://docs.anthropic.com/en/api/messages).
//!
//! The configured provider `anthropic` reads `ANTHROPIC_API_KEY` and `ANTHROPIC_URL`. To use
//! another key at runtime, such as each tenant's own, build one and pass it to the prompt:
//!
//! ```ignore
//! let anthropic = Anthropic::with_key(&tenant.anthropic_key);
//!
//! let response = agent.prompt("Hello").provider(anthropic).await?;
//! ```

mod errors;
mod request;
mod response;
mod stream;

use std::time::Duration;

use futures_util::future::BoxFuture;
use laravel::config::Section;
use laravel::http::client::{self, PendingRequest};
use laravel::time::ExactDuration;

use crate::error::Result;
use crate::provider::{GeneratesText, Provider, StepResponse, StepStream, TextRequest};

/// The `anthropic` provider's configuration.
///
/// Headers, the API version and beta flags have no variables. Set them in `with_config`:
/// `config.section_mut::<AnthropicConfig>().headers.push(("x-team".into(), "support".into()))`.
#[derive(Clone, Section)]
pub struct AnthropicConfig {
    #[env("ANTHROPIC_API_KEY")]
    pub key: Option<String>,
    #[env("ANTHROPIC_URL", default = "https://api.anthropic.com/v1")]
    pub url: String,
    /// The `anthropic-version` header.
    #[section(default = "2023-06-01")]
    pub version: String,
    /// The `anthropic-beta` header, for features in beta.
    pub beta: Option<String>,
    /// Headers every request sends, which win over the driver's own.
    pub headers: Vec<(String, String)>,
    #[section(default = "claude-sonnet-5-5")]
    pub default_model: String,
}

/// An Anthropic account: an API key and where to send requests.
#[derive(Clone)]
pub struct Anthropic {
    key: Option<String>,
    url: String,
    version: String,
    beta: Option<String>,
    headers: Vec<(String, String)>,
    default_model: String,
}

impl Anthropic {
    /// The provider for this API key, otherwise configured like the `anthropic` provider.
    pub fn with_key(key: impl Into<String>) -> Self {
        Self {
            key: Some(key.into()),
            ..Self::from_config(laravel::config().section::<AnthropicConfig>())
        }
    }

    /// The provider of this configuration.
    #[must_use]
    pub fn from_config(config: &AnthropicConfig) -> Self {
        Self {
            key: config.key.clone(),
            url: config.url.clone(),
            version: config.version.clone(),
            beta: config.beta.clone(),
            headers: config.headers.clone(),
            default_model: config.default_model.clone(),
        }
    }

    /// Send requests to this URL, such as a gateway, instead of `https://api.anthropic.com/v1`.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// Send this header with every request, replacing the driver's own of the same name.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Use this model for agents that don't name one.
    #[must_use]
    pub fn default_model(mut self, model: impl Into<String>) -> Self {
        self.default_model = model.into();
        self
    }

    fn client(&self, timeout: ExactDuration) -> PendingRequest {
        let mut client = client::base_url(self.url.trim_end_matches('/'))
            .timeout(timeout)
            .header("anthropic-version", &self.version);

        if let Some(key) = &self.key {
            client = client.header("x-api-key", key);
        }
        if let Some(beta) = &self.beta {
            client = client.header("anthropic-beta", beta);
        }
        for (name, value) in &self.headers {
            client = client.header(name, value);
        }

        // A short wait the provider asks for is worth one more attempt...
        client
            .retry(2, Duration::ZERO)
            .retry_when(|error, _attempt| errors::short_retry_after(error).is_some())
    }
}

impl std::fmt::Debug for Anthropic {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Anthropic")
            .field("url", &self.url)
            .field("default_model", &self.default_model)
            .finish_non_exhaustive()
    }
}

impl Provider for Anthropic {
    fn name(&self) -> &str {
        "anthropic"
    }

    fn driver(&self) -> &str {
        "anthropic"
    }

    fn default_text_model(&self) -> &str {
        &self.default_model
    }
}

impl GeneratesText for Anthropic {
    fn generate<'a>(&'a self, request: &'a TextRequest) -> BoxFuture<'a, Result<StepResponse>> {
        Box::pin(async move {
            let body = request::body(request, false)?;

            let response = self
                .client(request.timeout)
                .post("messages")
                .json(body)
                .await
                .map_err(|error| errors::from_client(self.name(), error))?;

            response::parse(self.name(), &request.model, response)
        })
    }

    fn stream<'a>(&'a self, request: &'a TextRequest) -> BoxFuture<'a, Result<StepStream>> {
        Box::pin(async move {
            let body = request::body(request, true)?;

            let response = self
                .client(request.timeout)
                .post("messages")
                .json(body)
                .stream()
                .await
                .map_err(|error| errors::from_client(self.name(), error))?;

            Ok(stream::chunks(
                self.name().to_owned(),
                request.model.clone(),
                &request.messages,
                response.events(),
            ))
        })
    }
}
