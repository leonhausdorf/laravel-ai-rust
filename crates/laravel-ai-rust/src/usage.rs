use std::ops::{Add, AddAssign};

use serde::{Deserialize, Serialize};

/// The tokens a prompt used.
///
/// `input_tokens` counts every input token, including those read from or written to the prompt
/// cache. A detail a provider didn't report is `None`, while a reported zero is `Some(0)`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// Input tokens read from the prompt cache.
    pub cache_read_tokens: Option<u64>,
    /// Input tokens written to the prompt cache.
    pub cache_write_tokens: Option<u64>,
    /// Output tokens the model spent reasoning.
    pub reasoning_tokens: Option<u64>,
}

impl Usage {
    /// Input and output tokens together.
    #[must_use]
    pub fn total_tokens(&self) -> u64 {
        self.input_tokens + self.output_tokens
    }

    /// Input tokens that neither came from nor went to the prompt cache.
    #[must_use]
    pub fn uncached_input_tokens(&self) -> u64 {
        self.input_tokens
            .saturating_sub(self.cache_read_tokens.unwrap_or_default())
            .saturating_sub(self.cache_write_tokens.unwrap_or_default())
    }
}

impl Add for Usage {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            input_tokens: self.input_tokens + other.input_tokens,
            output_tokens: self.output_tokens + other.output_tokens,
            cache_read_tokens: sum(self.cache_read_tokens, other.cache_read_tokens),
            cache_write_tokens: sum(self.cache_write_tokens, other.cache_write_tokens),
            reasoning_tokens: sum(self.reasoning_tokens, other.reasoning_tokens),
        }
    }
}

impl AddAssign for Usage {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

/// A detail stays unreported only when neither side reported it.
fn sum(one: Option<u64>, other: Option<u64>) -> Option<u64> {
    match (one, other) {
        (None, None) => None,
        _ => Some(one.unwrap_or_default() + other.unwrap_or_default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_keeps_a_detail_unreported_only_when_neither_side_reported_it() {
        let reported = Usage {
            input_tokens: 10,
            output_tokens: 5,
            cache_read_tokens: Some(4),
            ..Usage::default()
        };
        let unreported = Usage {
            input_tokens: 1,
            output_tokens: 2,
            ..Usage::default()
        };

        let total = reported + unreported;

        assert_eq!(total.input_tokens, 11);
        assert_eq!(total.output_tokens, 7);
        assert_eq!(total.cache_read_tokens, Some(4));
        assert_eq!(total.cache_write_tokens, None);
        assert_eq!(total.total_tokens(), 18);
    }

    #[test]
    fn uncached_input_leaves_out_both_cache_buckets() {
        let usage = Usage {
            input_tokens: 100,
            cache_read_tokens: Some(60),
            cache_write_tokens: Some(30),
            ..Usage::default()
        };

        assert_eq!(usage.uncached_input_tokens(), 10);
        assert_eq!(Usage::default().uncached_input_tokens(), 0);
    }

    #[test]
    fn usage_serializes_every_count_and_reads_it_back() {
        let usage = Usage {
            input_tokens: 3,
            output_tokens: 4,
            cache_read_tokens: Some(1),
            cache_write_tokens: None,
            reasoning_tokens: Some(2),
        };

        let json = serde_json::to_value(usage).unwrap();

        assert_eq!(json["cache_write_tokens"], serde_json::Value::Null);
        assert_eq!(serde_json::from_value::<Usage>(json).unwrap(), usage);
        assert_eq!(Usage::default().total_tokens(), 0);
    }
}
