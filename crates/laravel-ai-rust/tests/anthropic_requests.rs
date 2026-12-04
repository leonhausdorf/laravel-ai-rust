//! What the Anthropic driver sends: the request body, its headers, and where it goes.

mod common;

use common::*;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use laravel_ai::{AnthropicConfig, Error};
use serde_json::{Map, Value};

#[laravel::test(app = create)]
async fn the_request_carries_the_model_the_instructions_and_the_prompt(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake()
        .with(ANTHROPIC, text("Hello"))
        .prevent_stray_requests();

    Assistant.prompt("Hi").await?;

    http.assert_sent(|request| request.url() == "https://api.anthropic.com/v1/messages");
    let body = &bodies(&http)[0];
    assert_eq!(body["model"], "claude-sonnet-5-5");
    assert_eq!(body["system"], "You are a helpful assistant.");
    assert_eq!(
        body["messages"],
        json!([{ "role": "user", "content": [{ "type": "text", "text": "Hi" }] }])
    );
    assert_eq!(body["max_tokens"], 64_000);
    assert!(body.get("tools").is_none() && body.get("tool_choice").is_none());
    assert!(body.get("temperature").is_none() && body.get("top_p").is_none());

    Ok(())
}

#[laravel::test(app = create)]
async fn the_request_authenticates_with_the_api_key_and_version(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Hello"));

    Assistant.prompt("Hi").await?;

    http.assert_sent(|request| {
        request.has_header("x-api-key", "test-key")
            && request.has_header("anthropic-version", "2023-06-01")
    });

    Ok(())
}

fn without_key() -> Application {
    configure()
        .with_config(|config, _| config.section_mut::<AnthropicConfig>().key = None)
        .create()
}

#[laravel::test(app = without_key)]
async fn the_request_has_no_api_key_header_without_a_key(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Hello"));

    Assistant.prompt("Hi").await?;

    http.assert_sent(|request| request.header("x-api-key").is_none());

    Ok(())
}

fn behind_a_gateway() -> Application {
    configure()
        .with_env("ANTHROPIC_URL", "https://gateway.example.com/anthropic/v1/")
        .with_config(|config, _| {
            let anthropic = config.section_mut::<AnthropicConfig>();
            anthropic.headers.push(("X-Team".into(), "support".into()));
            anthropic
                .headers
                .push(("Anthropic-Version".into(), "2099-01-01".into()));
        })
        .create()
}

#[laravel::test(app = behind_a_gateway)]
async fn a_configured_base_url_and_headers_are_used(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("gateway.example.com/*", text("Hello"))
        .prevent_stray_requests();

    Assistant.prompt("Hi").await?;

    http.assert_sent(|request| {
        request.url() == "https://gateway.example.com/anthropic/v1/messages"
            && request.has_header("x-team", "support")
            && request.has_header("anthropic-version", "2099-01-01")
    });

    Ok(())
}

#[laravel::test(app = create)]
async fn a_runtime_provider_brings_its_own_key_url_and_headers(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake()
        .with("tenant.example.com/*", text("Hello"))
        .prevent_stray_requests();
    let anthropic = Anthropic::with_key("tenant-key")
        .url("https://tenant.example.com/v1")
        .header("x-tenant", "acme");

    let response = Assistant.prompt("Hi").provider(anthropic).await?;

    assert_eq!(response.text(), "Hello");
    http.assert_sent(|request| {
        request.url() == "https://tenant.example.com/v1/messages"
            && request.has_header("x-api-key", "tenant-key")
            && request.has_header("x-tenant", "acme")
    });

    Ok(())
}

#[agent(
    model = "claude-sonnet-4-6",
    temperature = 0.2,
    top_p = 0.9,
    max_tokens = 1024
)]
struct Sampled;

impl Agent for Sampled {
    fn instructions(&self) -> String {
        String::new()
    }
}

#[agent(model = "claude-sonnet-4-6", top_p = 0.9)]
struct Nucleus;

impl Agent for Nucleus {
    fn instructions(&self) -> String {
        String::new()
    }
}

#[laravel::test(app = create)]
async fn temperature_wins_over_top_p_and_only_models_that_accept_them_get_them(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Hello"));

    Sampled.prompt("Hi").await?;
    Nucleus.prompt("Hi").await?;
    Sampled.prompt("Hi").model("claude-sonnet-5-5").await?;

    let bodies = bodies(&http);
    assert_eq!(bodies[0]["temperature"], 0.2);
    assert!(bodies[0].get("top_p").is_none());
    assert_eq!(bodies[0]["max_tokens"], 1024);
    assert!(bodies[0].get("system").is_none());
    assert_eq!(bodies[1]["top_p"], 0.9);
    assert!(bodies[2].get("temperature").is_none() && bodies[2].get("top_p").is_none());
    assert_eq!(bodies[2]["model"], "claude-sonnet-5-5");

    Ok(())
}

#[derive(Deserialize, JsonSchema)]
struct Lookup {
    /// The contact's e-mail.
    email: String,
    /// How many results to return.
    limit: Option<u32>,
    filter: Filter,
}

#[derive(Deserialize, JsonSchema)]
struct Filter {
    active: bool,
}

/// Looks up a contact.
#[tool(name = "lookup_contact")]
async fn lookup(input: Lookup) -> laravel::Result<String> {
    Ok(format!(
        "{} {:?} {}",
        input.email, input.limit, input.filter.active
    ))
}

#[agent]
struct WithTools;

impl Agent for WithTools {
    fn instructions(&self) -> String {
        "Use your tools.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![lookup, fixed_number]
    }
}

#[laravel::test(app = create)]
async fn tools_are_sent_with_their_description_and_input_schema(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Hello"));

    WithTools.prompt("Hi").await?;

    let body = &bodies(&http)[0];
    assert_eq!(body["tool_choice"], json!({ "type": "auto" }));

    let lookup = &body["tools"][0];
    assert_eq!(lookup["name"], "lookup_contact");
    assert_eq!(lookup["description"], "Looks up a contact.");
    assert_eq!(lookup["input_schema"]["type"], "object");
    assert_eq!(
        lookup["input_schema"]["properties"]["email"]["description"],
        "The contact's e-mail."
    );
    assert_eq!(
        lookup["input_schema"]["required"],
        json!(["email", "filter"])
    );
    assert_eq!(
        lookup["input_schema"]["properties"]["filter"]["properties"]["active"]["type"],
        "boolean"
    );
    assert!(
        lookup["input_schema"].get("$schema").is_none()
            && lookup["input_schema"].get("$defs").is_none()
    );
    assert!(lookup.get("eager_input_streaming").is_none());

    let fixed = &body["tools"][1];
    assert_eq!(fixed["name"], "fixed_number");
    assert_eq!(
        fixed["input_schema"],
        json!({ "type": "object", "properties": {} })
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn a_streamed_request_asks_for_a_stream_and_eager_tool_input(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, streamed_text("Hello"));

    collect(WithTools.prompt("Hi").stream().await?).await;

    let body = &bodies(&http)[0];
    assert_eq!(body["stream"], true);
    assert_eq!(body["tools"][0]["eager_input_streaming"], true);

    Ok(())
}

#[agent]
struct Thinking;

impl Agent for Thinking {
    fn instructions(&self) -> String {
        "You think.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![fixed_number]
    }

    fn provider_options(&self, driver: &str) -> Map<String, Value> {
        match driver {
            "anthropic" => json!({ "thinking": { "type": "enabled", "budget_tokens": 10000 }, "max_tokens": 20000 })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            _ => Map::new(),
        }
    }
}

#[laravel::test(app = create)]
async fn provider_options_are_sent_in_every_step_and_win_over_the_drivers_fields(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(
        ANTHROPIC,
        client::sequence()
            .push(tool_call("fixed_number", "toolu_1", json!({})))
            .push(text("The number is 72019"))
            .when_empty(text("Hello")),
    );

    let response = Thinking.prompt("Generate a number").await?;
    Assistant.prompt("Hi").await?;

    assert_eq!(response.text(), "The number is 72019");
    let bodies = bodies(&http);
    for body in &bodies[..2] {
        assert_eq!(
            body["thinking"],
            json!({ "type": "enabled", "budget_tokens": 10000 })
        );
        assert_eq!(body["max_tokens"], 20000);
    }
    assert!(bodies[2].get("thinking").is_none());

    Ok(())
}

#[agent(cache_instructions)]
struct CachesInstructions;

impl Agent for CachesInstructions {
    fn instructions(&self) -> String {
        "You generate numbers.".to_owned()
    }
}

#[agent(cache_tool_definitions)]
struct CachesTools;

impl Agent for CachesTools {
    fn instructions(&self) -> String {
        "You generate numbers.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![lookup, fixed_number]
    }
}

#[agent(cache_instructions = "1h", cache_tool_definitions = "1h")]
struct CachesBothForAnHour;

impl Agent for CachesBothForAnHour {
    fn instructions(&self) -> String {
        "You generate numbers.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![fixed_number]
    }

    fn provider_options(&self, _driver: &str) -> Map<String, Value> {
        // A provider option that sets the same keys keeps the breakpoints...
        json!({ "system": "Overridden instructions." })
            .as_object()
            .cloned()
            .unwrap_or_default()
    }
}

#[agent(cache_instructions = "1h", cache_tool_definitions = "5m")]
struct MismatchedCache;

impl Agent for MismatchedCache {
    fn instructions(&self) -> String {
        "You generate numbers.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![fixed_number]
    }
}

#[agent(cache_instructions)]
struct AutomaticHourCache;

impl Agent for AutomaticHourCache {
    fn instructions(&self) -> String {
        "You generate numbers.".to_owned()
    }

    fn provider_options(&self, _driver: &str) -> Map<String, Value> {
        json!({ "cache_control": { "type": "ephemeral", "ttl": "1h" } })
            .as_object()
            .cloned()
            .unwrap_or_default()
    }
}

#[laravel::test(app = create)]
async fn cache_settings_mark_the_instructions_and_the_last_tool(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, text("Hello"));

    CachesInstructions.prompt("Hi").await?;
    CachesTools.prompt("Hi").await?;
    CachesBothForAnHour.prompt("Hi").await?;
    Assistant.prompt("Hi").await?;
    CachesTools.prompt("Hi").with_tools(Tools::new()).await?;

    let bodies = bodies(&http);
    assert!(bodies[4].get("tools").is_none());
    assert_eq!(
        bodies[0]["system"],
        json!([{ "type": "text", "text": "You generate numbers.", "cache_control": { "type": "ephemeral" } }])
    );
    assert_eq!(bodies[1]["system"], "You generate numbers.");
    assert!(bodies[1]["tools"][0].get("cache_control").is_none());
    assert_eq!(
        bodies[1]["tools"][1]["cache_control"],
        json!({ "type": "ephemeral" })
    );
    assert_eq!(
        bodies[2]["system"],
        json!([{ "type": "text", "text": "Overridden instructions.", "cache_control": { "type": "ephemeral", "ttl": "1h" } }])
    );
    assert_eq!(
        bodies[2]["tools"][0]["cache_control"],
        json!({ "type": "ephemeral", "ttl": "1h" })
    );
    assert_eq!(bodies[3]["system"], "You are a helpful assistant.");

    Ok(())
}

#[laravel::test(app = create)]
async fn a_streamed_request_carries_the_same_breakpoints(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(ANTHROPIC, streamed_text("Hello"));

    collect(CachesTools.prompt("Hi").stream().await?).await;

    assert_eq!(
        bodies(&http)[0]["tools"][1]["cache_control"],
        json!({ "type": "ephemeral" })
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn a_longer_cache_may_not_follow_a_shorter_one(_app: Application) {
    let http = client::fake().with(ANTHROPIC, text("Hello"));

    let mismatched = MismatchedCache.prompt("Hi").await.unwrap_err();
    let automatic = AutomaticHourCache.prompt("Hi").await.unwrap_err();

    assert!(
        matches!(mismatched, Error::InvalidRequest(message) if message.contains("one-hour instructions cache"))
    );
    assert!(
        matches!(automatic, Error::InvalidRequest(message) if message.contains("one-hour automatic cache"))
    );
    http.assert_nothing_sent();
}
