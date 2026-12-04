use laravel::http::client::Response;
use serde_json::{Map, Value, json};

use super::errors;
use crate::error::{Error, Result};
use crate::messages::{Replay, ToolCall};
use crate::provider::StepResponse;
use crate::response::{Citation, FinishReason, join_reasoning};
use crate::usage::Usage;

/// The step a Messages API response answers.
pub(super) fn parse(provider: &str, model: &str, response: Response) -> Result<StepResponse> {
    let data: Value = response.json().map_err(|error| Error::Provider {
        provider: provider.to_owned(),
        kind: "invalid_response".to_owned(),
        message: error.to_string(),
    })?;

    if data["type"] == "error" || !data.is_object() {
        let kind = data["error"]["type"].as_str().unwrap_or("unknown");
        let message = data["error"]["message"]
            .as_str()
            .unwrap_or("Unknown Anthropic error.");

        return Err(errors::from_stream(provider, kind, message));
    }

    let mut step = step(
        provider,
        data["model"].as_str().unwrap_or(model),
        data["content"].clone(),
        usage(&data["usage"]),
        finish_reason(data["stop_reason"].as_str().unwrap_or_default()),
    );
    step.raw = Some(response);

    Ok(step)
}

/// The step that these content blocks make up.
pub(super) fn step(
    provider: &str,
    model: &str,
    content: Value,
    usage: Usage,
    finish_reason: FinishReason,
) -> StepResponse {
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    let tool_calls: Vec<ToolCall> = blocks
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .map(|block| {
            ToolCall::new(
                block["id"].as_str().unwrap_or_default(),
                block["name"].as_str().unwrap_or_default(),
                block["input"].clone(),
            )
        })
        .collect();

    // Claude may end a message that calls tools with `end_turn`, and the tools must still run...
    let finish_reason = match finish_reason {
        FinishReason::Stop if !tool_calls.is_empty() => FinishReason::ToolCalls,
        other => other,
    };

    StepResponse {
        text: text(blocks),
        tool_calls,
        finish_reason,
        usage,
        provider: provider.to_owned(),
        model: model.to_owned(),
        reasoning: join_reasoning(
            blocks
                .iter()
                .filter(|block| block["type"] == "thinking")
                .map(|block| block["thinking"].as_str().unwrap_or_default()),
        ),
        citations: citations(blocks),
        replay: Some(Replay {
            driver: "anthropic".to_owned(),
            content,
        }),
        raw: None,
    }
}

/// The text blocks joined, with a blank line where a provider tool ran between them.
fn text(blocks: &[Value]) -> String {
    let mut text = String::new();
    let mut after_tool = false;

    for block in blocks {
        let kind = block["type"].as_str().unwrap_or_default();

        if kind == "text" {
            let part = block["text"].as_str().unwrap_or_default();
            if after_tool && !text.is_empty() {
                text.push_str(separator(&text, part));
            }
            text.push_str(part);
            after_tool = false;
        } else if is_provider_tool_block(kind) {
            after_tool = true;
        }
    }

    text
}

/// The separator between text written before a provider tool ran and text written after it.
pub(super) fn separator(before: &str, after: &str) -> &'static str {
    if before.ends_with('\n') || after.starts_with('\n') {
        ""
    } else {
        "\n\n"
    }
}

/// Whether the block is a provider tool's call or its result.
pub(super) fn is_provider_tool_block(kind: &str) -> bool {
    kind == "server_tool_use" || is_provider_tool_result(kind)
}

pub(super) fn is_provider_tool_result(kind: &str) -> bool {
    kind.ends_with("_tool_result")
}

fn citations(blocks: &[Value]) -> Vec<Citation> {
    let mut citations: Vec<Citation> = Vec::new();

    for block in blocks {
        let found = match block["type"].as_str() {
            Some("web_fetch_tool_result") => fetched(block).into_iter().collect(),
            Some("text") => block["citations"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter_map(searched)
                .collect(),
            _ => Vec::new(),
        };

        for citation in found {
            if !citations.iter().any(|known| known.url == citation.url) {
                citations.push(citation);
            }
        }
    }

    citations
}

/// The page a successful web fetch read.
pub(super) fn fetched(block: &Value) -> Option<Citation> {
    let result = &block["content"];
    let url = result["url"].as_str().filter(|url| !url.is_empty())?;

    (result["type"] == "web_fetch_result").then(|| Citation {
        url: url.to_owned(),
        title: result["content"]["title"].as_str().map(str::to_owned),
    })
}

/// The page a web search citation points to.
pub(super) fn searched(citation: &Value) -> Option<Citation> {
    (citation["type"] == "web_search_result_location").then(|| Citation {
        url: citation["url"].as_str().unwrap_or_default().to_owned(),
        title: citation["title"].as_str().map(str::to_owned),
    })
}

/// The usage Anthropic reports, whose input tokens leave out both cache buckets.
pub(super) fn usage(usage: &Value) -> Usage {
    let count = |field: &str| usage[field].as_u64();
    let cache_read_tokens = count("cache_read_input_tokens");
    let cache_write_tokens = count("cache_creation_input_tokens");

    Usage {
        input_tokens: count("input_tokens").unwrap_or_default()
            + cache_read_tokens.unwrap_or_default()
            + cache_write_tokens.unwrap_or_default(),
        output_tokens: count("output_tokens").unwrap_or_default(),
        cache_read_tokens,
        cache_write_tokens,
        reasoning_tokens: usage["output_tokens_details"]["thinking_tokens"].as_u64(),
    }
}

pub(super) fn merged_usage(message: &Map<String, Value>, delta: &Value) -> Usage {
    let mut merged = message.clone();
    if let Some(delta) = delta.as_object() {
        merged.extend(delta.clone());
    }

    usage(&json!(merged))
}

pub(super) fn finish_reason(stop_reason: &str) -> FinishReason {
    match stop_reason {
        "end_turn" | "stop_sequence" => FinishReason::Stop,
        "tool_use" => FinishReason::ToolCalls,
        "pause_turn" => FinishReason::Continue,
        "max_tokens" | "model_context_window_exceeded" => FinishReason::Length,
        "refusal" => FinishReason::ContentFilter,
        _ => FinishReason::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_after_a_provider_tool_is_set_apart_unless_a_line_already_ended() {
        assert_eq!(separator("Before", "after"), "\n\n");
        assert_eq!(separator("Before\n", "after"), "");
        assert_eq!(separator("Before", "\nafter"), "");
    }

    #[test]
    fn stop_reasons_map_to_finish_reasons() {
        let cases = [
            ("end_turn", FinishReason::Stop),
            ("stop_sequence", FinishReason::Stop),
            ("tool_use", FinishReason::ToolCalls),
            ("pause_turn", FinishReason::Continue),
            ("max_tokens", FinishReason::Length),
            ("model_context_window_exceeded", FinishReason::Length),
            ("refusal", FinishReason::ContentFilter),
            ("something_new", FinishReason::Unknown),
        ];

        for (stop_reason, finish_reason) in cases {
            assert_eq!(
                super::finish_reason(stop_reason),
                finish_reason,
                "{stop_reason}"
            );
        }
    }

    #[test]
    fn a_failed_fetch_cites_nothing() {
        let failed = json!({ "type": "web_fetch_tool_result", "content": { "type": "web_fetch_tool_error", "error_code": "url_not_accessible" } });
        let fetched_page = json!({ "type": "web_fetch_tool_result", "content": { "type": "web_fetch_result", "url": "https://laravel.com" } });

        assert_eq!(fetched(&failed), None);
        assert_eq!(
            fetched(&fetched_page).map(|citation| citation.url),
            Some("https://laravel.com".to_owned())
        );
    }
}
