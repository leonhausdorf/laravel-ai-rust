//! Faking agents in tests, so prompts answer with fixed responses instead of calling a provider.
//!
//! ```ignore
//! #[laravel::test(app = create)]
//! async fn summarizes(app: Application) {
//!     let ai = TicketAssistant::fake(["The customer waits for a call back."]);
//!
//!     app.post("/tickets/42/summaries").await.assert_ok();
//!
//!     ai.assert_prompted(|prompt| prompt.contains("two sentences"));
//! }
//! ```
//!
//! Like the framework's fakes, a fake belongs to the test's application and stays active until
//! its handle is dropped. The run around the fake is real: tools run, events dispatch, and
//! streams stream.

use std::any::{TypeId, type_name};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use futures_util::stream;
use laravel::container::Inject;

use crate::error::{Error, Result};
use crate::messages::{Message, ToolCall};
use crate::provider::{GeneratesText, Provider, StepChunk, StepResponse, StepStream, TextRequest};
use crate::response::{Citation, FinishReason};
use crate::streaming::StreamEvent;
use crate::usage::Usage;

/// The agents faked in an application. [`AiServiceProvider`](crate::AiServiceProvider)
/// registers it.
#[derive(Default)]
pub struct AgentFakes {
    fakes: Mutex<HashMap<TypeId, Arc<FakeAgent>>>,
}

impl AgentFakes {
    fn fakes(&self) -> MutexGuard<'_, HashMap<TypeId, Arc<FakeAgent>>> {
        self.fakes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The fake of the agent `A`, if a test faked it.
pub(crate) async fn active<A: 'static>() -> Option<Arc<FakeAgent>> {
    let fakes = laravel::resolve::<AgentFakes>().await.ok()?;

    fakes.fakes().get(&TypeId::of::<A>()).cloned()
}

/// What a faked agent answers a step with.
#[derive(Debug, Clone)]
pub enum FakeResponse {
    Text {
        text: String,
        reasoning: String,
        citations: Vec<Citation>,
    },
    /// The model calls a tool. The agent runs it, and the next response answers after it.
    ToolCall(ToolCall),
    /// The provider fails.
    Failure(Error),
}

impl FakeResponse {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            reasoning: String::new(),
            citations: Vec::new(),
        }
    }

    /// The same text, with the reasoning the model did before writing it.
    #[must_use]
    pub fn with_reasoning(self, reasoning: impl Into<String>) -> Self {
        match self {
            Self::Text {
                text, citations, ..
            } => Self::Text {
                text,
                reasoning: reasoning.into(),
                citations,
            },
            other => other,
        }
    }

    /// The same text, citing these sources.
    #[must_use]
    pub fn with_citations(self, citations: impl IntoIterator<Item = Citation>) -> Self {
        match self {
            Self::Text {
                text, reasoning, ..
            } => Self::Text {
                text,
                reasoning,
                citations: citations.into_iter().collect(),
            },
            other => other,
        }
    }
}

impl From<&str> for FakeResponse {
    fn from(text: &str) -> Self {
        Self::text(text)
    }
}

impl From<String> for FakeResponse {
    fn from(text: String) -> Self {
        Self::text(text)
    }
}

impl From<ToolCall> for FakeResponse {
    fn from(call: ToolCall) -> Self {
        Self::ToolCall(call)
    }
}

impl From<Error> for FakeResponse {
    fn from(error: Error) -> Self {
        Self::Failure(error)
    }
}

/// A prompt a faked agent received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedPrompt {
    pub prompt: String,
    pub provider: String,
    pub model: String,
}

impl RecordedPrompt {
    /// Whether the prompt contains `text`.
    #[must_use]
    pub fn contains(&self, text: &str) -> bool {
        self.prompt.contains(text)
    }
}

pub(crate) struct FakeAgent {
    script: Script,
    recorded: Mutex<Vec<RecordedPrompt>>,
    prevent_stray_prompts: AtomicBool,
}

enum Script {
    Sequence(Mutex<VecDeque<FakeResponse>>),
    Using(Box<dyn Fn(&RecordedPrompt) -> FakeResponse + Send + Sync>),
}

impl FakeAgent {
    pub(crate) fn record(&self, prompt: RecordedPrompt) {
        self.recorded().push(prompt);
    }

    fn recorded(&self) -> MutexGuard<'_, Vec<RecordedPrompt>> {
        self.recorded.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn respond(&self, prompt: &RecordedPrompt) -> Result<FakeResponse> {
        let scripted = match &self.script {
            Script::Sequence(responses) => responses
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front(),
            Script::Using(respond) => Some(respond(prompt)),
        };

        match scripted {
            Some(FakeResponse::Failure(error)) => Err(error),
            Some(response) => Ok(response),
            None if self.prevent_stray_prompts.load(Ordering::Relaxed) => {
                Err(Error::StrayPrompt(words(&prompt.prompt)))
            }
            None => Ok(FakeResponse::text(format!(
                "Fake response for prompt: {}",
                words(&prompt.prompt)
            ))),
        }
    }
}

/// The first ten words of a prompt.
fn words(prompt: &str) -> String {
    let words: Vec<&str> = prompt.split_whitespace().collect();

    if words.len() > 10 {
        format!("{}...", words[..10].join(" "))
    } else {
        words.join(" ")
    }
}

/// A faked agent's handle, with assertions about the prompts it received. Dropping it restores
/// the fake that was active before it, or the provider.
#[must_use = "bind the fake to a name, as in `let ai = Agent::fake(..)`, because dropping it ends the fake"]
pub struct AgentFake {
    agent: TypeId,
    agent_name: &'static str,
    fake: Arc<FakeAgent>,
    previous: Option<Arc<FakeAgent>>,
    fakes: Inject<AgentFakes>,
}

impl AgentFake {
    pub(crate) fn sequence<A: 'static>(responses: Vec<FakeResponse>) -> Self {
        Self::start::<A>(Script::Sequence(Mutex::new(responses.into())))
    }

    pub(crate) fn using<A: 'static>(
        respond: impl Fn(&RecordedPrompt) -> FakeResponse + Send + Sync + 'static,
    ) -> Self {
        Self::start::<A>(Script::Using(Box::new(respond)))
    }

    #[track_caller]
    fn start<A: 'static>(script: Script) -> Self {
        // An instance resolves without waiting, so faking stays synchronous like the framework's fakes...
        let fakes = laravel::resolve::<AgentFakes>()
            .now_or_never()
            .and_then(std::result::Result::ok)
            .expect("faking an agent needs `laravel_ai::AiServiceProvider` registered with the test's application");

        let fake = Arc::new(FakeAgent {
            script,
            recorded: Mutex::default(),
            prevent_stray_prompts: AtomicBool::new(false),
        });
        let previous = fakes.fakes().insert(TypeId::of::<A>(), Arc::clone(&fake));

        Self {
            agent: TypeId::of::<A>(),
            agent_name: type_name::<A>(),
            fake,
            previous,
            fakes,
        }
    }

    /// Fail prompts once the responses run out, instead of answering with a placeholder.
    pub fn prevent_stray_prompts(self) -> Self {
        self.fake
            .prevent_stray_prompts
            .store(true, Ordering::Relaxed);
        self
    }

    /// The prompts the agent received, in order.
    #[must_use]
    pub fn prompts(&self) -> Vec<RecordedPrompt> {
        self.fake.recorded().clone()
    }

    /// Assert that a prompt matches `predicate`.
    ///
    /// # Panics
    ///
    /// Panics when no prompt matches.
    #[track_caller]
    pub fn assert_prompted(&self, predicate: impl Fn(&RecordedPrompt) -> bool) -> &Self {
        let prompts = self.prompts();
        assert!(
            prompts.iter().any(predicate),
            "`{}` received no matching prompt; it received {prompts:#?}",
            self.agent_name,
        );
        self
    }

    /// Assert that no prompt matches `predicate`.
    ///
    /// # Panics
    ///
    /// Panics when a prompt matches.
    #[track_caller]
    pub fn assert_not_prompted(&self, predicate: impl Fn(&RecordedPrompt) -> bool) -> &Self {
        let prompts = self.prompts();
        assert!(
            !prompts.iter().any(predicate),
            "`{}` received an unexpected prompt; it received {prompts:#?}",
            self.agent_name,
        );
        self
    }

    /// Assert that the agent received exactly `count` prompts.
    ///
    /// # Panics
    ///
    /// Panics when the count differs.
    #[track_caller]
    pub fn assert_prompted_count(&self, count: usize) -> &Self {
        let received = self.fake.recorded().len();
        assert_eq!(
            received, count,
            "`{}` received {received} prompts instead of {count}",
            self.agent_name,
        );
        self
    }

    /// Assert that the agent received no prompt.
    ///
    /// # Panics
    ///
    /// Panics when it received one.
    #[track_caller]
    pub fn assert_never_prompted(&self) -> &Self {
        self.assert_prompted_count(0)
    }
}

impl Drop for AgentFake {
    fn drop(&mut self) {
        let mut fakes = self.fakes.fakes();
        let current = fakes.get(&self.agent);

        // A fake started later still runs until its own handle drops...
        if current.is_some_and(|current| Arc::ptr_eq(current, &self.fake)) {
            match self.previous.take() {
                Some(previous) => fakes.insert(self.agent, previous),
                None => fakes.remove(&self.agent),
            };
        }
    }
}

impl std::fmt::Debug for AgentFake {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AgentFake")
            .field("agent", &self.agent_name)
            .finish_non_exhaustive()
    }
}

/// Answers each step from a fake, under the name of the provider the prompt would have used.
pub(crate) struct FakeProvider {
    pub(crate) fake: Arc<FakeAgent>,
    pub(crate) name: String,
    pub(crate) driver: String,
    pub(crate) default_model: String,
}

impl FakeProvider {
    fn step(&self, request: &TextRequest) -> Result<StepResponse> {
        let prompt = RecordedPrompt {
            prompt: last_user_message(&request.messages),
            provider: self.name.clone(),
            model: request.model.clone(),
        };

        let step = StepResponse {
            usage: Usage::default(),
            provider: self.name.clone(),
            model: request.model.clone(),
            ..StepResponse::default()
        };

        match self.fake.respond(&prompt)? {
            FakeResponse::Text {
                text,
                reasoning,
                citations,
            } => Ok(StepResponse {
                text,
                reasoning,
                citations,
                finish_reason: FinishReason::Stop,
                ..step
            }),
            FakeResponse::ToolCall(call) => Ok(StepResponse {
                tool_calls: vec![call],
                finish_reason: FinishReason::ToolCalls,
                ..step
            }),
            FakeResponse::Failure(error) => Err(error),
        }
    }
}

fn last_user_message(messages: &[Message]) -> String {
    messages
        .iter()
        .rev()
        .find_map(|message| match message {
            Message::User(text) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

impl Provider for FakeProvider {
    fn name(&self) -> &str {
        &self.name
    }

    fn driver(&self) -> &str {
        &self.driver
    }

    fn default_text_model(&self) -> &str {
        &self.default_model
    }
}

impl GeneratesText for FakeProvider {
    fn generate<'a>(&'a self, request: &'a TextRequest) -> BoxFuture<'a, Result<StepResponse>> {
        Box::pin(async move { self.step(request) })
    }

    fn stream<'a>(&'a self, request: &'a TextRequest) -> BoxFuture<'a, Result<StepStream>> {
        Box::pin(async move {
            let step = self.step(request)?;
            let mut events = vec![StreamEvent::StreamStart {
                provider: step.provider.clone(),
                model: step.model.clone(),
            }];

            if !step.reasoning.is_empty() {
                let reasoning_id = laravel::str::uuid7().to_string();
                events.push(StreamEvent::ReasoningStart {
                    reasoning_id: reasoning_id.clone(),
                });
                events.extend(word_deltas(&step.reasoning).map(|delta| {
                    StreamEvent::ReasoningDelta {
                        reasoning_id: reasoning_id.clone(),
                        delta,
                    }
                }));
                events.push(StreamEvent::ReasoningEnd { reasoning_id });
            }

            let message_id = laravel::str::uuid7().to_string();
            if !step.text.is_empty() {
                events.push(StreamEvent::TextStart {
                    message_id: message_id.clone(),
                });
                events.extend(word_deltas(&step.text).map(|delta| StreamEvent::TextDelta {
                    message_id: message_id.clone(),
                    delta,
                }));
                events.push(StreamEvent::TextEnd {
                    message_id: message_id.clone(),
                });
            }
            events.extend(
                step.citations
                    .iter()
                    .cloned()
                    .map(|citation| StreamEvent::Citation {
                        message_id: message_id.clone(),
                        citation,
                    }),
            );

            events.extend(step.tool_calls.iter().cloned().map(StreamEvent::ToolCall));

            let chunks = events
                .into_iter()
                .map(StepChunk::Event)
                .chain([StepChunk::Finished(Box::new(step))])
                .map(Ok);

            Ok(Box::pin(stream::iter(chunks)) as StepStream)
        })
    }
}

/// The text a word at a time, each word after the first with the space before it.
fn word_deltas(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(' ').enumerate().map(|(index, word)| {
        if index == 0 {
            word.to_owned()
        } else {
            format!(" {word}")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placeholder_names_the_first_ten_words_of_the_prompt() {
        assert_eq!(words("one two three"), "one two three");
        assert_eq!(words("a b c d e f g h i j k l"), "a b c d e f g h i j...");
    }

    #[test]
    fn word_deltas_rebuild_the_text() {
        assert_eq!(
            word_deltas("Hello there world").collect::<String>(),
            "Hello there world"
        );
    }
}
