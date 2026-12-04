use std::time::Duration;

use laravel::http::client::{self, Response};
use serde_json::Value;

use crate::error::Error;

/// Anthropic's own `529 Overloaded`, and the statuses of gateways and Cloudflare in front of it.
const OVERLOADED: [u16; 7] = [529, 502, 503, 504, 520, 522, 524];

/// Error codes that mean the account ran out of credits, though they come with a `429`.
const INSUFFICIENT_CREDIT_CODES: [&str; 5] = [
    "insufficient_quota",
    "credit_balance_exhausted",
    "organization_spend_limit_exceeded",
    "project_spend_limit_exceeded",
    "organization_usage_limit_exceeded",
];

/// Words in an error message that mean the account ran out of credits.
const INSUFFICIENT_CREDIT_PATTERNS: [&str; 6] = [
    "credit balance",
    "insufficient",
    "quota exceeded",
    "exceeded your current quota",
    "billing",
    "usage limit",
];

/// The longest wait a request retries after, rather than failing.
const LONGEST_RETRY_AFTER: Duration = Duration::from_secs(10);

pub(super) fn from_client(provider: &str, error: client::Error) -> Error {
    match &error {
        client::Error::Connection(_) => Error::Connection {
            provider: provider.to_owned(),
            source: error,
        },
        client::Error::Status(response) => from_response(provider, response),
        _ => Error::Provider {
            provider: provider.to_owned(),
            kind: "invalid_response".to_owned(),
            message: error.to_string(),
        },
    }
}

fn from_response(provider: &str, response: &Response) -> Error {
    let provider = provider.to_owned();
    let status = response.status().as_u16();
    let body: Value = response.json().unwrap_or(Value::Null);
    let message = body["error"]["message"]
        .as_str()
        .map_or_else(|| response.text().into_owned(), str::to_owned);

    if status == 401 {
        return Error::InvalidApiKey { provider, message };
    }
    if is_insufficient_credits(status, &body) {
        return Error::InsufficientCredits { provider, message };
    }
    if status == 429 {
        return Error::RateLimited {
            provider,
            retry_after: retry_after(response),
        };
    }
    if OVERLOADED.contains(&status) {
        return Error::Overloaded {
            provider,
            status: Some(status),
        };
    }

    let lowercase = message.to_lowercase();
    if body["error"]["message"].is_string()
        && INSUFFICIENT_CREDIT_PATTERNS
            .iter()
            .any(|pattern| lowercase.contains(pattern))
    {
        return Error::InsufficientCredits { provider, message };
    }

    Error::Provider {
        provider,
        kind: body["error"]["type"]
            .as_str()
            .map_or_else(|| status.to_string(), str::to_owned),
        message,
    }
}

/// An error Anthropic reported within a stream, such as `overloaded_error`.
pub(super) fn from_stream(provider: &str, kind: &str, message: &str) -> Error {
    let provider = provider.to_owned();

    match kind {
        "overloaded_error" => Error::Overloaded {
            provider,
            status: None,
        },
        "rate_limit_error" => Error::RateLimited {
            provider,
            retry_after: None,
        },
        _ => Error::Provider {
            provider,
            kind: kind.to_owned(),
            message: message.to_owned(),
        },
    }
}

fn is_insufficient_credits(status: u16, body: &Value) -> bool {
    status == 402
        || (status == 429
            && ["code", "type"].iter().any(|field| {
                body["error"][field]
                    .as_str()
                    .is_some_and(|code| INSUFFICIENT_CREDIT_CODES.contains(&code))
            }))
}

fn retry_after(response: &Response) -> Option<Duration> {
    let seconds = response.header("retry-after")?.trim().parse().ok()?;

    Some(Duration::from_secs(seconds))
}

/// The wait a rate limited or overloaded response asked for, when it's short enough to retry.
pub(super) fn short_retry_after(error: &client::Error) -> Option<Duration> {
    let response = error.response()?;
    let status = response.status().as_u16();
    let body: Value = response.json().unwrap_or(Value::Null);

    if !(status == 429 || OVERLOADED.contains(&status)) || is_insufficient_credits(status, &body) {
        return None;
    }

    retry_after(response).filter(|wait| *wait <= LONGEST_RETRY_AFTER)
}
