use serde_json::{Map, Value, json};

use crate::agent::CacheTtl;
use crate::error::{Error, Result};
use crate::messages::Message;
use crate::provider::TextRequest;

/// How many tokens an answer may hold unless the agent says otherwise.
const DEFAULT_MAX_TOKENS: u32 = 64_000;

/// The body of a request to the Messages API.
pub(super) fn body(request: &TextRequest, stream: bool) -> Result<Value> {
    let mut body = Map::new();
    body.insert("model".into(), json!(request.model));
    body.insert("messages".into(), Value::Array(messages(&request.messages)));
    body.insert(
        "max_tokens".into(),
        json!(request.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS)),
    );

    if !request.instructions.is_empty() {
        body.insert("system".into(), json!(request.instructions));
    }

    if !request.tools.is_empty() {
        let tools = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.input_schema,
                })
            })
            .collect();
        body.insert("tools".into(), Value::Array(tools));
        body.insert("tool_choice".into(), json!({ "type": "auto" }));
    }

    if accepts_sampling(&request.model) {
        if let Some(temperature) = request.temperature {
            body.insert("temperature".into(), json!(temperature));
        } else if let Some(top_p) = request.top_p {
            body.insert("top_p".into(), json!(top_p));
        }
    }

    body.extend(request.provider_options.clone());

    if stream {
        // Stream each tool's input as Claude writes it, rather than once each field is complete...
        if let Some(Value::Array(tools)) = body.get_mut("tools") {
            for tool in tools.iter_mut().filter(|tool| tool.get("type").is_none()) {
                tool["eager_input_streaming"] = json!(true);
            }
        }
        body.insert("stream".into(), json!(true));
    }

    cache(&mut body, request)?;

    Ok(Value::Object(body))
}

fn messages(messages: &[Message]) -> Vec<Value> {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::User(text) => Some(json!({
                "role": "user",
                "content": [{ "type": "text", "text": text }],
            })),
            Message::Assistant(answer) => {
                if let Some(replay) = answer.replay.as_ref().filter(|replay| replay.driver == "anthropic") {
                    return Some(json!({ "role": "assistant", "content": with_object_inputs(&replay.content) }));
                }

                // Another provider's reasoning can't be rebuilt, since Anthropic needs its own signature...
                let mut content = Vec::new();
                if !answer.text.is_empty() {
                    content.push(json!({ "type": "text", "text": answer.text }));
                }
                for call in &answer.tool_calls {
                    content.push(json!({
                        "type": "tool_use",
                        "id": call.id,
                        "name": call.name,
                        "input": object(&call.arguments),
                    }));
                }

                (!content.is_empty()).then(|| json!({ "role": "assistant", "content": content }))
            }
            Message::ToolResults(results) => {
                let content: Vec<Value> = results
                    .iter()
                    .map(|result| {
                        let mut block = json!({
                            "type": "tool_result",
                            "tool_use_id": result.id,
                            "content": result.result,
                        });
                        if result.failed {
                            block["is_error"] = json!(true);
                        }
                        block
                    })
                    .collect();

                Some(json!({ "role": "user", "content": content }))
            }
        })
        .collect()
}

/// The blocks of a replayed answer, with each tool's input an object even when it's empty.
fn with_object_inputs(content: &Value) -> Value {
    let Value::Array(blocks) = content else {
        return content.clone();
    };

    blocks
        .iter()
        .map(|block| {
            let mut block = block.clone();
            if matches!(block["type"].as_str(), Some("tool_use" | "server_tool_use")) {
                block["input"] = object(&block["input"]);
            }
            block
        })
        .collect()
}

fn object(arguments: &Value) -> Value {
    match arguments {
        Value::Object(_) => arguments.clone(),
        _ => json!({}),
    }
}

/// Marks the instructions and the tools as cache breakpoints, as the agent asks.
fn cache(body: &mut Map<String, Value>, request: &TextRequest) -> Result<()> {
    let instructions = request.cache_instructions;
    let tools = request.cache_tool_definitions;

    // Anthropic reads breakpoints in order, so a longer-lived one may not follow a shorter-lived one...
    if instructions == Some(CacheTtl::OneHour)
        && tools.is_some_and(|tools| tools != CacheTtl::OneHour)
    {
        return Err(Error::InvalidRequest(
            "a one-hour instructions cache needs the tool definitions cache to last one hour too"
                .to_owned(),
        ));
    }
    let automatic = body
        .get("cache_control")
        .and_then(|control| control["ttl"].as_str());
    if automatic == Some("1h")
        && [instructions, tools]
            .into_iter()
            .flatten()
            .any(|ttl| ttl != CacheTtl::OneHour)
    {
        return Err(Error::InvalidRequest(
            "a one-hour automatic cache needs every cache breakpoint to last one hour too"
                .to_owned(),
        ));
    }

    if let (Some(ttl), Some(system)) = (instructions, body.get_mut("system")) {
        let mut blocks = match system.take() {
            Value::String(text) => vec![json!({ "type": "text", "text": text })],
            Value::Array(blocks) => blocks,
            other => vec![other],
        };
        if let Some(last) = blocks.last_mut() {
            last["cache_control"] = cache_control(ttl);
        }
        *system = Value::Array(blocks);
    }

    if let (Some(ttl), Some(Value::Array(definitions))) = (tools, body.get_mut("tools"))
        && let Some(last) = definitions.last_mut()
    {
        last["cache_control"] = cache_control(ttl);
    }

    Ok(())
}

fn cache_control(ttl: CacheTtl) -> Value {
    match ttl {
        CacheTtl::ProviderDefault => json!({ "type": "ephemeral" }),
        CacheTtl::FiveMinutes => json!({ "type": "ephemeral", "ttl": "5m" }),
        CacheTtl::OneHour => json!({ "type": "ephemeral", "ttl": "1h" }),
    }
}

/// Whether the model accepts `temperature` and `top_p`. Claude 3 and the Claude 4 models up to
/// 4.6 do; later models reject them.
fn accepts_sampling(model: &str) -> bool {
    let Some(name) = model.strip_prefix("claude-") else {
        return false;
    };
    if name.starts_with("3-") {
        return true;
    }

    let Some(version) = ["opus-4", "sonnet-4", "haiku-4"]
        .iter()
        .find_map(|family| name.strip_prefix(family))
    else {
        return false;
    };

    let parts: Vec<&str> = match version.strip_prefix('-') {
        Some(rest) => rest.split('-').collect(),
        None if version.is_empty() => Vec::new(),
        None => return false,
    };
    let is_minor =
        |part: &str| part.len() == 1 && ('0'..='6').contains(&part.chars().next().unwrap_or('x'));
    let is_date =
        |part: &str| part.len() == 8 && part.chars().all(|character| character.is_ascii_digit());

    match parts.as_slice() {
        [] => true,
        [only] => is_minor(only) || is_date(only),
        [minor, date] => is_minor(minor) && is_date(date),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::accepts_sampling;

    #[test]
    fn only_models_up_to_claude_4_6_accept_sampling_parameters() {
        for model in [
            "claude-3-haiku-20240307",
            "claude-sonnet-4",
            "claude-sonnet-4-5",
            "claude-opus-4-1-20250805",
            "claude-haiku-4-20250101",
            "claude-sonnet-4-6",
        ] {
            assert!(
                accepts_sampling(model),
                "{model} should accept sampling parameters"
            );
        }

        for model in [
            "claude-sonnet-4-7",
            "claude-sonnet-5-5",
            "claude-opus-4-1-2025",
            "gpt-4o",
            "claude-sonnet-45",
        ] {
            assert!(
                !accepts_sampling(model),
                "{model} should reject sampling parameters"
            );
        }
    }
}
