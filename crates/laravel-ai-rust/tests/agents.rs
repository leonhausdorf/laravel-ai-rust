//! Agents: their settings, the conversation they carry, and what a prompt may override.

mod common;

use std::time::Duration;

use common::*;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use laravel_ai::{CacheTtl, DeclaredSettings, Error, Settings, ToolCall};

#[agent(
    model = "claude-opus-5-5",
    provider = "anthropic",
    max_steps = 8,
    max_tokens = 2048,
    temperature = 0.2,
    top_p = 1,
    timeout = 30,
    cache_instructions,
    cache_tool_definitions = "1h",
    repair_tool_calls
)]
struct Configured;

impl Agent for Configured {
    fn instructions(&self) -> String {
        "You are configured.".to_owned()
    }
}

#[test]
fn the_agent_attribute_declares_the_settings() {
    assert_eq!(
        Configured::declared_settings(),
        Settings {
            provider: Some("anthropic".into()),
            model: Some("claude-opus-5-5".into()),
            max_steps: Some(8),
            max_tokens: Some(2048),
            temperature: Some(0.2),
            top_p: Some(1.0),
            timeout: Some(Duration::from_secs(30)),
            cache_instructions: Some(CacheTtl::ProviderDefault),
            cache_tool_definitions: Some(CacheTtl::OneHour),
            repair_tool_calls: true,
        }
    );
    assert_eq!(Assistant::declared_settings(), Settings::default());
}

struct Tenant {
    model: &'static str,
}

#[agent(model = "claude-opus-5-5")]
struct PerTenant {
    tenant: Tenant,
}

impl Agent for PerTenant {
    fn instructions(&self) -> String {
        String::new()
    }

    fn settings(&self) -> Settings {
        Settings {
            model: Some(self.tenant.model.to_owned()),
            ..Self::declared_settings()
        }
    }
}

#[laravel::test(app = create)]
async fn the_settings_method_wins_over_the_attribute_and_the_prompt_over_both(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Hi"));

    Configured.prompt("Hi").await?;
    PerTenant {
        tenant: Tenant {
            model: "claude-haiku-5-5",
        },
    }
    .prompt("Hi")
    .await?;
    PerTenant {
        tenant: Tenant {
            model: "claude-haiku-5-5",
        },
    }
    .prompt("Hi")
    .model("claude-fable-5-2")
    .timeout(30.seconds())
    .await?;

    let models: Vec<_> = bodies(&http)
        .iter()
        .map(|body| body["model"].clone())
        .collect();
    assert_eq!(
        models,
        ["claude-opus-5-5", "claude-haiku-5-5", "claude-fable-5-2"]
    );
    assert_eq!(bodies(&http)[0]["max_tokens"], 2048);

    Ok(())
}

#[agent(provider = "openai")]
struct ElsewhereAgent;

impl Agent for ElsewhereAgent {
    fn instructions(&self) -> String {
        String::new()
    }
}

#[laravel::test(app = create)]
async fn an_unknown_provider_fails_before_anything_is_sent(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Hi"));

    let unknown = ElsewhereAgent.prompt("Hi").await.unwrap_err();
    let streamed = ElsewhereAgent.prompt("Hi").stream().await.unwrap_err();
    let chosen = ElsewhereAgent.prompt("Hi").provider("anthropic").await?;

    assert!(matches!(unknown, Error::UnknownProvider(name) if name == "openai"));
    assert!(matches!(streamed, Error::UnknownProvider(_)));
    assert_eq!(chosen.text(), "Hi");
    http.assert_sent_count(1);

    Ok(())
}

fn defaulting_to_another_provider() -> Application {
    configure()
        .with_env("AI_DEFAULT_PROVIDER", "gemini")
        .create()
}

#[laravel::test(app = defaulting_to_another_provider)]
async fn the_default_provider_comes_from_the_environment(_app: Application) {
    let error = Assistant.prompt("Hi").await.unwrap_err();

    assert!(matches!(error, Error::UnknownProvider(name) if name == "gemini"));
}

#[agent]
struct Conversational {
    history: Vec<Message>,
}

impl Agent for Conversational {
    fn instructions(&self) -> String {
        "You remember.".to_owned()
    }

    fn messages(&self) -> Vec<Message> {
        self.history.clone()
    }
}

#[laravel::test(app = create)]
async fn the_conversation_is_sent_ahead_of_the_prompt(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Your name is Taylor."));
    let agent = Conversational {
        history: vec![
            Message::user("My name is Taylor."),
            Message::assistant("Nice to meet you, Taylor."),
        ],
    };

    let response = agent
        .prompt("What is my name?")
        .with_messages([Message::user("This came from the browser.")])
        .await?;

    assert_eq!(response.text(), "Your name is Taylor.");
    assert_eq!(
        bodies(&http)[0]["messages"],
        json!([
            { "role": "user", "content": [{ "type": "text", "text": "This came from the browser." }] },
            { "role": "user", "content": [{ "type": "text", "text": "My name is Taylor." }] },
            { "role": "assistant", "content": [{ "type": "text", "text": "Nice to meet you, Taylor." }] },
            { "role": "user", "content": [{ "type": "text", "text": "What is my name?" }] },
        ])
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn a_conversation_with_tool_calls_is_rebuilt_for_the_provider(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Still 72019."));
    let first = NumberAgent::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!(null))),
        "72019".into(),
    ]);
    let earlier = NumberAgent.prompt("A number").await?;
    drop(first);

    let mut history = vec![Message::user("A number")];
    history.extend(earlier.messages().iter().cloned());
    Conversational { history }.prompt("And again?").await?;

    let messages = &bodies(&http)[0]["messages"];
    assert_eq!(
        messages[1],
        json!({ "role": "assistant", "content": [{ "type": "tool_use", "id": "call_1", "name": "fixed_number", "input": {} }] })
    );
    assert_eq!(
        messages[2],
        json!({ "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "call_1", "content": "72019" }] })
    );
    assert_eq!(
        messages[3],
        json!({ "role": "assistant", "content": [{ "type": "text", "text": "72019" }] })
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn a_failed_tool_result_in_the_conversation_is_flagged_as_an_error(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Sorry."));
    let history = vec![
        Message::user("A number"),
        // Another provider's answer, whose reasoning Anthropic can't take, is rebuilt...
        Message::Assistant(laravel_ai::AssistantMessage {
            text: String::new(),
            tool_calls: vec![ToolCall::new(
                "call_1",
                "fixed_number",
                json!({ "digits": [5] }),
            )],
            replay: Some(laravel_ai::Replay {
                driver: "openai".into(),
                content: json!([{ "type": "reasoning", "summary": [] }]),
            }),
        }),
        Message::ToolResults(vec![laravel_ai::ToolResult {
            id: "call_1".into(),
            name: "fixed_number".into(),
            arguments: json!({}),
            result: "The tool call failed: boom".into(),
            failed: true,
        }]),
    ];

    Conversational { history }.prompt("What happened?").await?;

    let messages = &bodies(&http)[0]["messages"];
    assert_eq!(
        messages[1]["content"],
        json!([{ "type": "tool_use", "id": "call_1", "name": "fixed_number", "input": { "digits": [5] } }])
    );
    assert_eq!(messages[2]["content"][0]["is_error"], true);

    Ok(())
}
