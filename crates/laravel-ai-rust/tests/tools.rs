//! Tools: their input, their services, and what the model reads when a call goes wrong.

mod common;

use std::collections::HashMap;

use common::*;
use laravel::testing::prelude::*;
use laravel_ai::prelude::*;
use laravel_ai::{Error, Tool, ToolCall};

struct Contacts(HashMap<&'static str, &'static str>);

fn with_contacts() -> Application {
    configure()
        .with_services(|app| {
            app.instance(Contacts(HashMap::from([(
                "taylor@example.com",
                "Taylor Otwell",
            )])));
        })
        .create()
}

#[derive(Deserialize, JsonSchema)]
struct FindContact {
    /// The contact's e-mail.
    email: String,
}

/// Looks up a contact by e-mail.
///
/// Returns the contact's name.
#[tool]
async fn find_contact(input: FindContact, contacts: Inject<Contacts>) -> laravel::Result<String> {
    match contacts.0.get(input.email.as_str()) {
        Some(name) => Ok((*name).to_owned()),
        None => Err(laravel::Error::msg(format!(
            "no contact has the e-mail {}",
            input.email
        ))),
    }
}

#[agent(max_steps = 5)]
struct Support;

impl Agent for Support {
    fn instructions(&self) -> String {
        "You help customers.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![find_contact]
    }
}

#[laravel::test(app = with_contacts)]
async fn a_tool_function_describes_itself_and_receives_its_input_and_services(
    _app: Application,
) -> laravel::Result<()> {
    let tool = find_contact::Tool;

    assert_eq!(tool.name(), "find_contact");
    assert_eq!(
        tool.description(),
        "Looks up a contact by e-mail.\n\nReturns the contact's name."
    );
    assert_eq!(tool.input_schema()["required"], json!(["email"]));
    assert_eq!(
        tool.invoke(json!({ "email": "taylor@example.com" }))
            .await
            .unwrap(),
        "Taylor Otwell"
    );

    let contacts: Inject<Contacts> = laravel::resolve().await?;
    let name = find_contact(
        FindContact {
            email: "taylor@example.com".into(),
        },
        contacts,
    )
    .await?;
    assert_eq!(name, "Taylor Otwell");

    Ok(())
}

#[laravel::test(app = with_contacts)]
async fn invalid_arguments_go_back_to_the_model_so_it_can_try_again(
    _app: Application,
) -> laravel::Result<()> {
    let _ai = Support::fake([
        FakeResponse::from(ToolCall::new(
            "call_1",
            "find_contact",
            json!({ "mail": "taylor@example.com" }),
        )),
        FakeResponse::from(ToolCall::new(
            "call_2",
            "find_contact",
            json!({ "email": "taylor@example.com" }),
        )),
        "It's Taylor.".into(),
    ]);

    let response = Support.prompt("Who is taylor@example.com?").await?;

    let results: Vec<_> = response.tool_results().collect();
    assert!(results[0].failed);
    assert!(
        results[0]
            .result
            .starts_with("The arguments are invalid: missing field `email`"),
        "{}",
        results[0].result
    );
    assert!(!results[1].failed, "{}", results[1].result);
    assert_eq!(results[1].result, "Taylor Otwell");
    assert_eq!(response.text(), "It's Taylor.");

    Ok(())
}

#[laravel::test(app = with_contacts)]
async fn a_failing_tool_tells_the_model_and_the_run_continues(
    _app: Application,
) -> laravel::Result<()> {
    let _ai = Support::fake([
        FakeResponse::from(ToolCall::new(
            "call_1",
            "find_contact",
            json!({ "email": "nobody@example.com" }),
        )),
        "I couldn't find them.".into(),
    ]);

    let response = Support.prompt("Who is nobody@example.com?").await?;

    let result = response.tool_results().next().unwrap();
    assert!(result.failed);
    assert_eq!(
        result.error(),
        Some("The tool call failed: no contact has the e-mail nobody@example.com")
    );
    assert_eq!(response.text(), "I couldn't find them.");

    Ok(())
}

#[laravel::test(app = create)]
async fn a_tool_without_its_service_fails_like_a_failing_tool(
    _app: Application,
) -> laravel::Result<()> {
    let _ai = Support::fake([
        FakeResponse::from(ToolCall::new(
            "call_1",
            "find_contact",
            json!({ "email": "taylor@example.com" }),
        )),
        "Sorry.".into(),
    ]);

    let response = Support.prompt("Who is taylor@example.com?").await?;

    let result = response.tool_results().next().unwrap();
    assert!(
        result.failed && result.result.contains("Contacts"),
        "{}",
        result.result
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn calling_a_tool_the_agent_lacks_fails_the_run(_app: Application) {
    let _ai = Assistant::fake([ToolCall::new("call_1", "delete_everything", json!({}))]);

    let error = Assistant.prompt("Hi").await.unwrap_err();

    assert!(matches!(error, Error::NoSuchTool(name) if name == "delete_everything"));
}

#[agent(repair_tool_calls)]
struct Repairing;

impl Agent for Repairing {
    fn instructions(&self) -> String {
        "You generate numbers.".to_owned()
    }

    fn tools(&self) -> Tools {
        tools![fixed_number]
    }
}

#[laravel::test(app = create)]
async fn an_agent_that_repairs_tool_calls_tells_the_model_which_tools_exist(
    _app: Application,
) -> laravel::Result<()> {
    let script = || {
        [
            FakeResponse::from(ToolCall::new("call_1", "random_number", json!({}))),
            FakeResponse::from(ToolCall::new("call_2", "fixed_number", json!({}))),
            "72019".into(),
        ]
    };
    let _ai = Repairing::fake(script().into_iter().chain(script()));

    let response = Repairing.prompt("Generate a number").await?;
    let streamed = collect(Repairing.prompt("Generate a number").stream().await?).await;

    let results: Vec<_> = response.tool_results().collect();
    assert!(results[0].failed);
    assert_eq!(
        results[0].result,
        "Tool 'random_number' does not exist. Available tools: fixed_number."
    );
    // Repairing adds a step to the budget, so the corrected call still runs...
    assert_eq!(results[1].result, "72019");
    assert_eq!(response.text(), "72019");
    assert!(streamed.iter().any(|event| matches!(event, StreamEvent::ToolResult(result) if result.failed && result.result.starts_with("Tool 'random_number'"))));

    Ok(())
}

#[laravel::test(app = create)]
async fn an_unknown_tool_on_the_final_step_is_reported_as_not_run(
    _app: Application,
) -> laravel::Result<()> {
    let _ai = NumberAgent::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!({}))),
        FakeResponse::from(ToolCall::new("call_2", "random_number", json!({}))),
    ]);

    let response = NumberAgent.prompt("Generate a number").await?;

    let results: Vec<_> = response.tool_results().collect();
    assert_eq!(
        results[1].result,
        "The agent reached its maximum number of steps without running this tool call."
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn a_streamed_call_of_a_tool_the_agent_lacks_fails_the_stream(
    _app: Application,
) -> laravel::Result<()> {
    let _ai = Assistant::fake([ToolCall::new("call_1", "delete_everything", json!({}))]);

    let results: Vec<_> =
        laravel::stream::StreamExt::collect::<Vec<_>>(Assistant.prompt("Hi").stream().await?).await;

    assert!(matches!(results.last(), Some(Err(Error::NoSuchTool(_)))));

    Ok(())
}

#[laravel::test(app = with_contacts)]
async fn a_failing_tool_streams_a_failed_result(_app: Application) -> laravel::Result<()> {
    let _ai = Support::fake([
        FakeResponse::from(ToolCall::new(
            "call_1",
            "find_contact",
            json!({ "email": "nobody@example.com" }),
        )),
        "Not found.".into(),
    ]);

    let events = collect(
        Support
            .prompt("Who is nobody@example.com?")
            .stream()
            .await?,
    )
    .await;

    assert!(events.iter().any(|event| matches!(
        event,
        StreamEvent::ToolResult(result) if result.failed && result.result == "The tool call failed: no contact has the e-mail nobody@example.com"
    )));

    Ok(())
}

#[laravel::test(app = create)]
async fn runtime_tools_replace_the_agents_tools(_app: Application) -> laravel::Result<()> {
    let _ai = Assistant::fake([
        FakeResponse::from(ToolCall::new("call_1", "fixed_number", json!({}))),
        "72019".into(),
    ]);
    let declared = NumberAgent::fake([ToolCall::new("call_1", "fixed_number", json!({}))]);

    let response = Assistant
        .prompt("Generate a number")
        .with_tools(tools![fixed_number])
        .await?;
    let replaced = NumberAgent
        .prompt("Generate a number")
        .with_tools(Tools::new())
        .await
        .unwrap_err();

    assert_eq!(response.tool_results().next().unwrap().result, "72019");
    assert!(matches!(replaced, Error::NoSuchTool(_)));
    declared.assert_prompted_count(1);

    Ok(())
}

/// Says hello.
#[tool]
async fn greet() -> laravel::Result<&'static str> {
    Ok("Hello!")
}

/// Echoes its input as JSON.
#[tool]
async fn echo(input: serde_json::Value) -> Result<serde_json::Value, std::io::Error> {
    Ok(input)
}

#[laravel::test]
async fn a_tool_may_return_text_or_json_and_any_error() {
    assert_eq!(
        greet::Tool.invoke(serde_json::Value::Null).await.unwrap(),
        "Hello!"
    );
    assert_eq!(
        echo::Tool.invoke(json!({ "a": 1 })).await.unwrap(),
        r#"{"a":1}"#
    );
    assert_eq!(
        Tools::new()
            .with(greet::Tool)
            .with(echo::Tool)
            .iter()
            .map(|tool| tool.name().to_owned())
            .collect::<Vec<_>>(),
        ["greet", "echo"]
    );
}
