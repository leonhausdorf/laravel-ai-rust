//! Tools the model may call while an agent runs.
//!
//! Most tools are async functions marked [`#[tool]`](crate::tool). Their doc comment is the
//! description the model reads, their first argument is the input the model writes, and any
//! further arguments are services as `Inject<T>`:
//!
//! ```ignore
//! /// Looks up a contact by e-mail.
//! #[tool]
//! async fn find_contact(input: FindContact, contacts: Inject<Contacts>) -> laravel::Result<String> {
//!     Ok(contacts.find(&input.email).await?.name)
//! }
//!
//! #[derive(Deserialize, JsonSchema)]
//! struct FindContact {
//!     /// The contact's e-mail.
//!     email: String,
//! }
//! ```
//!
//! When the model writes arguments that don't fit the input, the tool doesn't run, and the model
//! reads why, so it can call the tool again with better arguments.

use std::fmt;
use std::sync::Arc;

use futures_util::future::BoxFuture;
use laravel::container::Inject;
use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

/// A tool the model may call.
///
/// [`#[tool]`](crate::tool) implements it for an async function. Implement it yourself for a
/// tool that's configured at runtime.
pub trait Tool: Send + Sync + 'static {
    /// The name the model calls the tool by.
    fn name(&self) -> &str;

    /// What the tool does, for the model.
    fn description(&self) -> &str;

    /// The JSON Schema of the tool's input, an object.
    fn input_schema(&self) -> Value;

    /// Run the tool with the arguments the model wrote, and return what the model reads.
    fn invoke(&self, arguments: Value) -> BoxFuture<'_, Result<String, ToolError>>;
}

/// Why a tool call didn't return a result.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ToolError {
    /// The model's arguments don't fit the tool's input. The model reads the reason and may try
    /// again.
    #[error("The arguments are invalid: {0}")]
    InvalidArguments(String),

    /// The tool itself failed. The run continues, and the model reads that the call failed.
    #[error("{0}")]
    Failed(laravel::Error),
}

impl From<laravel::Error> for ToolError {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error)
    }
}

/// The tools of an agent or a prompt, usually built with [`tools!`](crate::tools!).
#[derive(Clone, Default)]
pub struct Tools(Vec<Arc<dyn Tool>>);

impl Tools {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same tools and one more.
    #[must_use]
    pub fn with(mut self, tool: impl Tool) -> Self {
        self.0.push(Arc::new(tool));
        self
    }

    /// The tool the model calls by `name`.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.0.iter().find(|tool| tool.name() == name)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn Tool>> {
        self.0.iter()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The tools' names, separated by commas, or `none`.
    pub(crate) fn names(&self) -> String {
        let names: Vec<&str> = self.0.iter().map(|tool| tool.name()).collect();

        if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        }
    }
}

impl FromIterator<Arc<dyn Tool>> for Tools {
    fn from_iter<I: IntoIterator<Item = Arc<dyn Tool>>>(tools: I) -> Self {
        Self(tools.into_iter().collect())
    }
}

impl fmt::Debug for Tools {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.0.iter().map(|tool| tool.name()))
            .finish()
    }
}

/// Builds [`Tools`] from functions marked [`#[tool]`](crate::tool):
/// `tools![find_contact, crate::tools::set_status]`.
///
/// For a tool that's a value of your own, use [`Tools::with`].
#[macro_export]
macro_rules! tools {
    ($($($segment:ident)::+),* $(,)?) => {
        <$crate::Tools as ::std::iter::FromIterator<::std::sync::Arc<dyn $crate::Tool>>>::from_iter([
            $(::std::sync::Arc::new($($segment)::+::Tool) as ::std::sync::Arc<dyn $crate::Tool>),*
        ])
    };
}

/// The JSON Schema of a tool's input `T`, as models expect it: an object with its nested types
/// written in place.
#[must_use]
pub fn input_schema<T: JsonSchema>() -> Value {
    let schema = SchemaSettings::draft2020_12()
        .with(|settings| settings.inline_subschemas = true)
        .into_generator()
        .into_root_schema_for::<T>();

    let mut schema = match schema.to_value() {
        Value::Object(schema) => schema,
        _ => Map::new(),
    };
    schema.remove("$schema");
    schema.remove("title");
    schema.entry("type").or_insert_with(|| json!("object"));
    schema.entry("properties").or_insert_with(|| json!({}));

    Value::Object(schema)
}

/// The schema of a tool that takes no input.
#[must_use]
pub fn empty_input_schema() -> Value {
    json!({ "type": "object", "properties": {} })
}

#[doc(hidden)]
pub fn __arguments<T: DeserializeOwned>(arguments: Value) -> Result<T, ToolError> {
    // A model may send no arguments at all for a tool whose input fields are all optional...
    let arguments = if arguments.is_null() {
        json!({})
    } else {
        arguments
    };

    serde_json::from_value(arguments)
        .map_err(|error| ToolError::InvalidArguments(error.to_string()))
}

#[doc(hidden)]
pub async fn __inject<T: Send + Sync + 'static>() -> Result<Inject<T>, ToolError> {
    Ok(laravel::resolve::<T>().await?)
}

#[doc(hidden)]
pub fn __output<T, E>(result: Result<T, E>) -> Result<String, ToolError>
where
    T: ToolOutput,
    E: Into<laravel::Error>,
{
    result
        .map(ToolOutput::into_text)
        .map_err(|error| ToolError::Failed(error.into()))
}

/// What a tool function may return for the model to read: text, or JSON.
pub trait ToolOutput {
    fn into_text(self) -> String;
}

impl ToolOutput for String {
    fn into_text(self) -> String {
        self
    }
}

impl ToolOutput for &str {
    fn into_text(self) -> String {
        self.to_owned()
    }
}

impl ToolOutput for Value {
    fn into_text(self) -> String {
        match self {
            Value::String(text) => text,
            other => other.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_no_tools_are_none() {
        assert_eq!(Tools::new().names(), "none");
    }

    #[derive(serde::Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct Nested {
        inner: Inner,
        tags: Vec<String>,
    }

    #[derive(serde::Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct Inner {
        value: u8,
    }

    #[test]
    fn an_input_schema_is_an_object_with_its_nested_types_in_place() {
        let schema = input_schema::<Nested>();

        assert_eq!(schema["type"], "object");
        assert_eq!(
            schema["properties"]["inner"]["properties"]["value"]["type"],
            "integer"
        );
        assert_eq!(schema["properties"]["tags"]["items"]["type"], "string");
        assert!(schema.get("$defs").is_none() && schema.get("title").is_none());
    }

    #[test]
    fn missing_arguments_count_as_an_empty_object() {
        #[derive(Debug, serde::Deserialize)]
        struct Optional {
            limit: Option<u8>,
        }

        let parsed: Optional = __arguments(Value::Null).unwrap();
        let invalid = __arguments::<Optional>(json!({ "limit": "many" })).unwrap_err();

        assert_eq!(parsed.limit, None);
        assert!(matches!(invalid, ToolError::InvalidArguments(_)));
    }
}
