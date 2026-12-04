use std::time::Duration;

use laravel::http::client;

/// The result of prompting an agent.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why prompting an agent failed.
///
/// `?` turns it into a `laravel::Error`, so a handler may return it as is. To tell the cases
/// apart there, find it with `error.downcast_ref::<laravel_ai::Error>()`.
#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    /// The agent or the prompt names a provider that isn't configured.
    #[error("there's no AI provider named `{0}`")]
    UnknownProvider(String),

    /// The provider refused the API key, or no key was given.
    #[error("{provider} refused the API key: {message}")]
    InvalidApiKey { provider: String, message: String },

    /// The account has run out of credits or quota.
    #[error("{provider} has no credits left: {message}")]
    InsufficientCredits { provider: String, message: String },

    /// The provider limits how often it may be called, and the limit was reached.
    #[error("{provider} is rate limiting requests")]
    RateLimited {
        provider: String,
        /// How long the provider asked to wait, when it said.
        retry_after: Option<Duration>,
    },

    /// The provider is overloaded or briefly unavailable.
    #[error("{provider} is overloaded")]
    Overloaded {
        provider: String,
        /// The HTTP status, unless the provider reported it within a stream.
        status: Option<u16>,
    },

    /// No response arrived, because the provider couldn't be reached or took too long.
    #[error("{provider} couldn't be reached: {source}")]
    Connection {
        provider: String,
        #[source]
        source: client::Error,
    },

    /// The provider answered with an error the other variants don't describe.
    #[error("{provider} failed with `{kind}`: {message}")]
    Provider {
        provider: String,
        /// The provider's name for the error, such as `invalid_request_error`, or the status.
        kind: String,
        message: String,
    },

    /// The agent's settings ask for a request the provider doesn't accept.
    #[error("{0}")]
    InvalidRequest(String),

    /// The model called a tool the agent doesn't have. Give the agent `repair_tool_calls` to
    /// tell the model instead.
    #[error("the model called the tool `{0}`, which the agent doesn't have")]
    NoSuchTool(String),

    /// A faked agent ran out of responses after `prevent_stray_prompts`.
    #[error("the fake agent has no response for the prompt `{0}`")]
    StrayPrompt(String),

    /// The application failed while the agent ran, such as a listener of one of its events.
    #[error("{0}")]
    Application(laravel::Error),
}

impl Error {
    /// Whether another attempt, or another provider, may succeed: the provider was rate
    /// limiting, overloaded, or couldn't be reached.
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::RateLimited { .. } | Self::Overloaded { .. } | Self::Connection { .. }
        )
    }
}

/// Reports the error, or the application's own error it carries.
pub(crate) fn report(error: Error) {
    match error {
        Error::Application(error) => laravel::report(error),
        error => laravel::report(error),
    }
}

impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        Self::Application(error)
    }
}
