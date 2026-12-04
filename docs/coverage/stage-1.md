# Stage 1 coverage

The upstream tests of [laravel/ai](https://github.com/laravel/ai) v1.5.0 (`aaf12499`) that concern stage 1, each with what became of it in `laravel-ai-rust`. Paths are relative to `crates/laravel-ai-rust`, and each covered test names the Rust test that checks the behaviour.

- **covered**: a Rust test checks the behaviour.
- **unnecessary**: Rust or the API's design makes the test moot, for example because the compiler enforces it. The reason follows.
- **out of scope**: a later stage in [UPSTREAM.md](../../UPSTREAM.md) brings the feature.

700 upstream tests: 272 covered, 86 unnecessary, 342 out of scope.

Upstream test files that concern only later stages (other providers, images, audio, transcription, embeddings, reranking, classification, files, stores, MCP, stored conversations, sub-agents, approvals, middleware, skills, broadcasting, console commands) are not listed.

## `tests/Feature/AgentFakeTest.php`

- agents can be faked: covered, `tests/fakes.rs` `a_faked_agent_answers_in_order_then_with_a_placeholder`
- can assert agent was never prompted: covered, `tests/fakes.rs` `an_agent_that_was_never_prompted_passes_assert_never_prompted`
- fake responses may expose a raw http response: unnecessary, a fake answers without HTTP, so its response has no raw HTTP response; tests that need one fake the HTTP client (`tests/anthropic_responses.rs` `the_raw_http_response_of_each_step_is_kept`)
- agents can be faked with no predefined responses: covered, `tests/fakes.rs` `a_faked_agent_answers_in_order_then_with_a_placeholder`
- agents can be faked with a single closure that is invoked for every prompt: covered, `tests/fakes.rs` `a_fake_may_answer_each_prompt_with_a_closure_or_fail`
- agents can prevent stray prompts: covered, `tests/fakes.rs` `a_fake_that_prevents_stray_prompts_fails_once_it_runs_out`
- agents with structured output can be faked: out of scope, stage 2, structured output
- agents with structured output can be faked with no predefined responses: out of scope, stage 2, structured output
- agents with structured output faked with a string still return a structured response: out of scope, stage 2, structured output
- fake closures can throw exceptions: covered, `tests/fakes.rs` `a_fake_may_answer_each_prompt_with_a_closure_or_fail`
- structured agents with empty schemas fall back to a text response: out of scope, stage 2, structured output
- agents can fake paused approval responses and assert resume prompts: out of scope, stage 2, tool approvals
- faked paused approval responses persist the pending tool call: out of scope, stage 2, tool approvals
- agent streams can be faked: covered, `tests/fakes.rs` `a_faked_stream_streams_the_reasoning_and_text_a_word_at_a_time`
- faked agents can stream the reasoning that preceded an answer: covered, `tests/fakes.rs` `a_faked_stream_streams_the_reasoning_and_text_a_word_at_a_time`
- a faked stream reports no reasoning when the model did not reason: covered, `tests/fakes.rs` `a_faked_stream_calls_tools_and_streams_no_text_for_an_empty_answer`
- faked agents can stream the sources an answer cited: covered, `tests/fakes.rs` `a_faked_answer_may_cite_sources_and_streams_them`
- a faked stream reports no sources when the answer cited nothing: covered, `tests/fakes.rs` `a_faked_answer_may_cite_sources_and_streams_them`
- faked stream events share the response invocation id: unnecessary, stream events carry no IDs of their own; the stream and every agent event carry the run's `invocation_id`
- faked empty response streams without text events: covered, `tests/fakes.rs` `a_faked_stream_calls_tools_and_streams_no_text_for_an_empty_answer`
- faked tool calls emit a tool call event while streaming: covered, `tests/fakes.rs` `a_faked_stream_calls_tools_and_streams_no_text_for_an_empty_answer`
- faked paused approval responses emit a tool call event before the approval request: out of scope, stage 2, tool approvals
- a faked agent runs an approved tool when resuming its paused tool call: out of scope, stage 2, tool approvals
- a faked agent resumes a pause faked with pending approvals: out of scope, stage 2, tool approvals
- a faked agent runs an approved tool when resuming with prompt: out of scope, stage 2, tool approvals
- a faked agent rejects decisions that do not match its paused tool call like the real gateway: out of scope, stage 2, tool approvals
- a faked agent keeps answering a wildcard over a pause that includes a tool it does not have: out of scope, stage 2, tool approvals
- a faked agent keeps answering a pause for an approvable tool that does not require approval: out of scope, stage 2, tool approvals
- queued agents can be faked: out of scope, stage 2, queueing
- queued agents can be faked and then callback is executed: out of scope, stage 2, queueing
- queued agents can be faked and then callback is not executed if queue is faked: out of scope, stage 2, queueing
- can assert agent was never queued: out of scope, stage 2, queueing
- assert queued does not throw undefined key when agent was never queued: out of scope, stage 2, queueing
- assert not queued does not throw undefined key when agent was never queued: out of scope, stage 2, queueing
- queued agents accept ai provider enum: out of scope, stage 2, queueing
- prompt accepts ai provider enum: unnecessary, there is no provider enum: `.provider(..)` takes a configured name or a provider value, and the compiler checks the value can generate text
- stream accepts ai provider enum: unnecessary, there is no provider enum: `.provider(..)` takes a configured name or a provider value, and the compiler checks the value can generate text
- timeout can be passed to agent prompt: covered, `tests/custom_provider.rs` `the_timeout_is_sixty_seconds_unless_the_agent_or_the_prompt_says_otherwise`
- timeout defaults to sdk default when not provided: covered, `tests/custom_provider.rs` `the_timeout_is_sixty_seconds_unless_the_agent_or_the_prompt_says_otherwise`
- timeout can be passed to agent stream: covered, `tests/custom_provider.rs` `the_timeout_is_sixty_seconds_unless_the_agent_or_the_prompt_says_otherwise`
- timeout is preserved when revising agent prompt: out of scope, stage 2, agent middleware
- revising a resume prompt is a no-op since it carries no prompt text: out of scope, stage 2, agent middleware

## `tests/Feature/AgentAttributeTest.php`

- text generation options can be created from agent attributes: covered, `tests/agents.rs` `the_agent_attribute_declares_the_settings`
- text generation options are null when agent has no attributes: covered, `tests/agents.rs` `the_agent_attribute_declares_the_settings`
- text generation options can be resolved from agent methods: covered, `tests/agents.rs` `the_settings_method_wins_over_the_attribute_and_the_prompt_over_both`
- agent methods take priority over attributes: covered, `tests/agents.rs` `the_settings_method_wins_over_the_attribute_and_the_prompt_over_both`
- null return from agent method falls back to attributes: unnecessary, `settings()` returns every setting at once, starting from `declared_settings()`, so no single method can return nothing
- non-public or parameterized option methods are ignored: unnecessary, `settings()` is a trait method with a fixed signature, which the compiler checks
- provider attribute is used when prompting: covered, `tests/agents.rs` `an_unknown_provider_fails_before_anything_is_sent`

## `tests/Feature/AgentEventsTest.php`

- a synchronous prompt threads one invocation id through the prompt and its events: covered, `tests/events.rs` `a_prompt_dispatches_its_events_under_one_invocation_id`
- step middleware receives the invocation id the run reports: out of scope, stage 2, agent middleware
- every failover attempt shares the run invocation id: out of scope, stage 2, failover
- a nested sub agent sharing the parent provider instance does not overwrite the parent tool invocation id: out of scope, stage 2, sub-agents
- step events are dispatched for each step of a tool calling run: covered, `tests/events.rs` `each_step_and_tool_call_of_a_run_dispatches_events`
- step completed carries the whole step response: covered, `tests/events.rs` `a_prompt_dispatches_its_events_under_one_invocation_id`
- starting step carries the messages and options the step is sent with: covered, `tests/events.rs` `each_step_and_tool_call_of_a_run_dispatches_events`
- conversation title generation does not report steps against the run that triggered it: out of scope, stage 2, stored conversations
- conversation title generation is reported as its own agent run: out of scope, stage 2, stored conversations
- a failed conversation title run falls back to the prompt without failing the turn: out of scope, stage 2, stored conversations
- a turn that fails after a step reports its title run against the failed run: out of scope, stage 2, stored conversations
- a throwing listener on the title run does not fail the turn: out of scope, stage 2, stored conversations
- disabled conversation title generation makes no title call: out of scope, stage 2, stored conversations
- step events are dispatched on the streaming path: covered, `tests/events.rs` `a_stream_dispatches_its_events_once_it_ends`
- a step that throws carries no stream error: covered, `tests/events.rs` `a_failing_step_dispatches_step_failed_and_agent_failed_instead_of_agent_prompted`
- a failed step identifies the provider and model that failed it: covered, `tests/events.rs` `a_failing_step_dispatches_step_failed_and_agent_failed_instead_of_agent_prompted`
- every step event names the provider and model the step ran against: covered, `tests/events.rs` `a_prompt_dispatches_its_events_under_one_invocation_id`
- a throwing tool dispatches tool failed and the run continues: covered, `tests/events.rs` `a_failing_tool_dispatches_tool_failed_and_the_run_continues`
- a sub agent that throws dispatches tool failed and the run continues: out of scope, stage 2, sub-agents
- a sub agent that throws while streamed as a tool dispatches tool failed and the run continues: out of scope, stage 2, sub-agents
- a sub agent that throws after streaming output ends its tool call with a failed result: out of scope, stage 2, sub-agents
- a tool that fails while resuming an approval reports the failure once and continues the run: out of scope, stage 2, tool approvals
- a sub agent prompt is linked to the parent invocation and tool invocation: out of scope, stage 2, sub-agents
- an agent prompted from a hand written tool is linked to the parent invocation: out of scope, stage 2, sub-agents
- the parent invocation is restored once a tool call finishes: out of scope, stage 2, sub-agents
- the parent invocation never travels outside the current process: out of scope, stage 2, sub-agents
- a recoverable failover does not report the run as failed: out of scope, stage 2, failover
- a recoverable failover does not report the streamed run as failed: out of scope, stage 2, failover
- a run that exhausts every provider reports the failure once: out of scope, stage 2, failover
- a streamed run that exhausts every provider reports the failure once: out of scope, stage 2, failover
- a single provider run with no failover still reports a failoverable failure: covered, `tests/events.rs` `a_failing_step_dispatches_step_failed_and_agent_failed_instead_of_agent_prompted`
- a single provider stream with no failover still reports a failoverable failure: covered, `tests/events.rs` `a_failing_stream_dispatches_agent_failed_instead_of_agent_streamed`
- a failing gateway dispatches step failed and agent failed instead of agent prompted: covered, `tests/events.rs` `a_failing_step_dispatches_step_failed_and_agent_failed_instead_of_agent_prompted`
- a failing stream dispatches agent failed instead of agent streamed: covered, `tests/events.rs` `a_failing_stream_dispatches_agent_failed_instead_of_agent_streamed`
- a provider error inside the stream closes the step it opened: covered, `tests/anthropic_streaming.rs` `a_provider_error_mid_tool_input_fails_the_step_without_reporting_the_input`
- a streamed failure after the stream started reports the run as failed: covered, `tests/anthropic_streaming.rs` `a_provider_error_mid_tool_input_fails_the_step_without_reporting_the_input`

## `tests/Feature/AgentInputTest.php`

- a user message may be given as the prompt: out of scope, stage 2, attachments
- a user message may be given as the prompt when streaming: out of scope, stage 2, attachments
- agent input resolves to its user message: out of scope, stage 3, reading chat input for the web chat
- agent input resolves to its approval decisions before its user message: out of scope, stage 2, tool approvals
- empty agent input is rejected: out of scope, stage 3, reading chat input for the web chat
- ad-hoc message history is sent ahead of the prompt: covered, `tests/agents.rs` `the_conversation_is_sent_ahead_of_the_prompt`
- ad-hoc message history may be given as raw arrays: unnecessary, messages are typed `Message` values, so there are no untyped arrays to read
- ad-hoc message history may be given as UI message arrays: out of scope, stage 3, reading chat input for the web chat
- ad-hoc message history may not be combined with a conversational agent: unnecessary, an agent's `messages()` is plain context, not a stored conversation, so both combine in a defined order, the prompt's messages first (`tests/agents.rs` `the_conversation_is_sent_ahead_of_the_prompt`)
- ad-hoc message history does not leak into a later prompt: unnecessary, `with_messages` belongs to one `PendingPrompt`, which awaiting it consumes
- agent input resolves to its approval decisions when broadcasting on the queue: out of scope, stage 2, queueing
- a user message keeps its attachments when broadcasting on the queue: out of scope, stage 2, queueing

## `tests/Feature/AgentProviderOptionsTest.php`

- text generation options can extract provider options for openai: out of scope, stage 4, other providers
- text generation options can extract provider options for anthropic: covered, `tests/anthropic_requests.rs` `provider_options_are_sent_in_every_step_and_win_over_the_drivers_fields`
- text generation options accept string provider: unnecessary, `provider_options` receives the driver as a `&str`
- text generation options return empty array for unknown provider: covered, `tests/anthropic_requests.rs` `provider_options_are_sent_in_every_step_and_win_over_the_drivers_fields`
- text generation options have null provider options when agent does not implement interface: unnecessary, `provider_options` is a trait method whose default returns an empty map
- provider options are passed through when prompting: covered, `tests/anthropic_requests.rs` `provider_options_are_sent_in_every_step_and_win_over_the_drivers_fields`
- provider options default to null when not provided: covered, `tests/anthropic_requests.rs` `provider_options_are_sent_in_every_step_and_win_over_the_drivers_fields`

## `tests/Feature/AgentRetryAfterTest.php`

- a rate limited provider is retried after its Retry-After delay before failing over: covered, `tests/anthropic_responses.rs` `a_short_retry_after_is_waited_for_once_before_failing`

## `tests/Feature/AgentWithToolsTest.php`

- runtime tools replace the tools the agent declares: covered, `tests/tools.rs` `runtime_tools_replace_the_agents_tools`
- a runtime tool closure receives the declared tools: unnecessary, build the replacement from the agent's own tools before prompting, as in `.with_tools(agent.tools().with(extra))`
- runtime tools reach an agent that does not implement has tools: covered, `tests/tools.rs` `runtime_tools_replace_the_agents_tools`
- runtime tools persist across invocations of the same instance: unnecessary, a prompt consumes the agent, and runtime tools belong to that prompt
- with tools is chainable and the last call wins: unnecessary, `with_tools` sets the prompt's tools, so the last call wins by construction
- a paused approval resumes only when the runtime tools are re-applied: out of scope, stage 2, tool approvals
- an ungated tool call in the resumed history is settled instead of executed: out of scope, stage 2, tool approvals
- middleware may swap the tools for a step: out of scope, stage 2, agent middleware
- a resume prompt keeps its tools when middleware attempts a swap: out of scope, stage 2, agent middleware
- an agent with skills receives the load skill tool: out of scope, stage 2, skills
- an agent declaring a load skill tool has its skills merged into it with a warning: out of scope, stage 2, skills

## `tests/Feature/AiManagerDefaultConfigTest.php`

- string default works: covered, `tests/agents.rs` `the_default_provider_comes_from_the_environment`
- array default via Ai facade throws helpful error: unnecessary, `AI_DEFAULT_PROVIDER` is one name in a `String` field
- array default via agent prompt throws helpful error: unnecessary, `AI_DEFAULT_PROVIDER` is one name in a `String` field
- failover provider list still works: out of scope, stage 2, failover

## `tests/Feature/AiManagerTest.php`

- can get an openai provider instance: out of scope, stage 4, other providers
- provider type is ensured: unnecessary, capabilities are traits; `.provider(..)` takes only providers that implement `GeneratesText`, checked by the compiler
- a configured provider casts to its driver: unnecessary, `Provider::driver()` returns the driver
- an on-demand provider cannot replace a configured provider: unnecessary, a provider built at runtime is a plain value handed to the prompt, never registered under a name, so there is nothing to replace, flush or leak between jobs
- an on-demand provider cannot take a built-in provider name: unnecessary, a provider built at runtime is a plain value handed to the prompt, never registered under a name, so there is nothing to replace, flush or leak between jobs
- rebuilding a named on-demand provider uses the new configuration: unnecessary, a provider built at runtime is a plain value handed to the prompt, never registered under a name, so there is nothing to replace, flush or leak between jobs
- an on-demand provider keeps its internal flag out of its additional configuration: unnecessary, a provider built at runtime is a plain value handed to the prompt, never registered under a name, so there is nothing to replace, flush or leak between jobs
- flushing state forgets on-demand providers but keeps configured providers: unnecessary, a provider built at runtime is a plain value handed to the prompt, never registered under a name, so there is nothing to replace, flush or leak between jobs
- on-demand providers are flushed while the queue worker loops: unnecessary, a provider built at runtime is a plain value handed to the prompt, never registered under a name, so there is nothing to replace, flush or leak between jobs
- on-demand providers are flushed when an octane operation terminates: unnecessary, a provider built at runtime is a plain value handed to the prompt, never registered under a name, so there is nothing to replace, flush or leak between jobs
- driver extensions survive between queue jobs: out of scope, stage 4, custom drivers

## `tests/Feature/NativeStreamResponseTest.php`

- a streamed response is sent with headers that stop a proxy buffering it: covered, `tests/stream_responses.rs` `an_ag_ui_stream_wraps_the_run_in_run_and_step_events`

## `tests/Feature/ToolFailureRecoveryTest.php`

- a throwing tool returns a failed result to the model: covered, `tests/tools.rs` `a_failing_tool_tells_the_model_and_the_run_continues`
- a throwing tool streams a failed result: covered, `tests/tools.rs` `a_failing_tool_streams_a_failed_result`
- an exception from a tool event listener still fails the run: covered, `tests/events.rs` `a_failing_listener_fails_the_run_rather_than_the_tool`
- a tool failed listener that rethrows fails the run with the tool exception: covered, `tests/events.rs` `a_failing_listener_fails_the_run_rather_than_the_tool`

## `tests/Feature/ToolRequestValidationTest.php`

- tool request arguments can be validated: covered, `tests/tools.rs` `invalid_arguments_go_back_to_the_model_so_it_can_try_again`
- invalid tool request arguments throw a validation exception: unnecessary, arguments deserialize into the tool's input type, and serde rejects arguments that don't fit before the tool runs (`src/tools.rs` `missing_arguments_count_as_an_empty_object`)
- a validation failure is returned to the model as the tool result: covered, `tests/tools.rs` `invalid_arguments_go_back_to_the_model_so_it_can_try_again`

## `tests/Feature/VercelDataProtocolStreamTest.php`

- a text stream emits start, delta, and end parts for the message: covered, `src/streaming/vercel.rs` `a_text_stream_emits_start_delta_and_end_parts`
- a reasoning stream emits start, delta, and end parts for the reasoning block: covered, `src/streaming/vercel.rs` `reasoning_and_an_untitled_citation_have_parts_of_their_own`
- a cited text stream emits a source url part for the cited page: covered, `src/streaming/vercel.rs` `tool_input_and_citations_and_provider_tools_have_parts_of_their_own`
- a url citation without a title omits only the title from the source url part: covered, `src/streaming/vercel.rs` `reasoning_and_an_untitled_citation_have_parts_of_their_own`
- an unknown citation type is skipped instead of ending the stream: unnecessary, `Citation` is one type, a cited URL, so there is no unknown kind to skip
- a failed stream emits an error part instead of a finish part: covered, `src/streaming/vercel.rs` `a_failed_stream_emits_an_error_part_instead_of_a_finish`
- a paused stream emits an approval request part for each pending approval: out of scope, stage 2, tool approvals
- a resumed stream emits the approved tool output for the prior turn tool call: out of scope, stage 2, tool approvals
- a resumed stream may continue an existing client-side message: out of scope, stage 2, tool approvals
- a resumed chat streams the approved tool output into its assistant message: out of scope, stage 2, tool approvals
- a rejected approval streams as a denied tool output: out of scope, stage 2, tool approvals
- a tool result without a prior call or existing message is skipped: covered, `src/streaming/vercel.rs` `a_failed_tool_call_streams_an_output_error_and_a_result_without_a_call_is_skipped`
- an unexecuted tool call streams as a tool output error: covered, `src/streaming/vercel.rs` `a_failed_tool_call_streams_an_output_error_and_a_result_without_a_call_is_skipped`
- a failed tool call without an error message streams a default error text: unnecessary, a failed `ToolResult` always carries its reason in `result`
- the finish part carries the stream usage and finish reason as message metadata: covered, `src/streaming/vercel.rs` `a_text_stream_emits_start_delta_and_end_parts`
- finish reasons outside the Vercel enum emit as other: covered, `src/streaming/vercel.rs` `finish_reasons_outside_the_sdk_emit_as_other`
- an unknown finish reason emits as other: covered, `src/streaming/vercel.rs` `finish_reasons_outside_the_sdk_emit_as_other`
- a provider tool event emits as a custom provider part: covered, `src/streaming/vercel.rs` `tool_input_and_citations_and_provider_tools_have_parts_of_their_own`
- a multi-step stream emits one finish part with combined usage and the final reason: covered, `src/streaming/vercel.rs` `a_multi_step_stream_emits_one_finish_with_combined_usage_and_the_final_reason`
- an exception mid-stream is reported and emitted as a masked terminal error part: covered, `tests/stream_responses.rs` `an_application_failure_streams_a_masked_error`
- a provider stream error followed by the loop exception emits a single error part: covered, `src/streaming/vercel.rs` `a_failed_stream_emits_an_error_part_instead_of_a_finish`
- an unexpected exception after an error part is still reported: unnecessary, an in-band provider error always arrives as an `Error` event followed by its own error, and the run reports any later failure, such as a failing listener, itself
- a stream end after an error does not emit finish parts: covered, `src/streaming/vercel.rs` `a_failed_stream_emits_an_error_part_instead_of_a_finish`
- a tool executed within the stream emits its input and output parts: covered, `tests/stream_responses.rs` `a_vercel_stream_is_one_message_of_steps_ended_by_done`
- a tool input streamed by the provider emits start and delta parts before the input is available: covered, `src/streaming/vercel.rs` `tool_input_and_citations_and_provider_tools_have_parts_of_their_own`
- a tool input that never completed emits an input error part: covered, `src/streaming/vercel.rs` `tool_input_and_citations_and_provider_tools_have_parts_of_their_own`
- a tool input error for a call that never started still emits an input error part: covered, `src/streaming/vercel.rs` `tool_input_and_citations_and_provider_tools_have_parts_of_their_own`
- a tool still producing its output emits preliminary parts without changing the run lifecycle: out of scope, stage 2, sub-agents

## `tests/Feature/AgentUserInteractionProtocolStreamTest.php`

- a text stream emits run, step, and text message events: covered, `src/streaming/ag_ui.rs` `a_text_stream_emits_run_step_and_text_message_events`
- the run finished event carries the combined usage and finish reason: covered, `src/streaming/ag_ui.rs` `a_text_stream_emits_run_step_and_text_message_events`
- a multi step run combines the usage of every step: covered, `src/streaming/ag_ui.rs` `a_multi_step_run_wraps_each_step_and_combines_their_usage`
- the response is served as an unbuffered event stream: covered, `tests/stream_responses.rs` `an_ag_ui_stream_wraps_the_run_in_run_and_step_events`
- a first turn stream emits the thread id the conversation is stored under: out of scope, stage 2, stored conversations
- a remembered stream reports the assistant row it wrote: out of scope, stage 2, stored conversations
- a stored run reports the row it wrote for the prompt: out of scope, stage 2, stored conversations
- a stored run also reports its message ids in the run finished metadata: out of scope, stage 2, stored conversations
- a stream that persists nothing omits the message id: out of scope, stage 2, stored conversations
- an ownerless approval stream persists the thread id it emits: out of scope, stage 2, tool approvals
- a run without an explicit identity falls back to the conversation and invocation ids: covered, `tests/stream_responses.rs` `an_ag_ui_stream_wraps_the_run_in_run_and_step_events`
- rendering the same response twice emits the same run: unnecessary, `into_ag_ui` consumes the `AgentStream`, so a run renders once
- a run without a conversation generates a thread id: covered, `tests/stream_responses.rs` `an_ag_ui_stream_wraps_the_run_in_run_and_step_events`
- a reasoning stream wraps the reasoning message in reasoning events: covered, `src/streaming/ag_ui.rs` `reasoning_is_wrapped_in_reasoning_events`
- a tool executed within the run emits its call and result events: covered, `tests/stream_responses.rs` `an_ag_ui_stream_wraps_the_run_in_run_and_step_events`
- preliminary tool output streams as an activity snapshot beside the terminal tool result: out of scope, stage 2, sub-agents
- a tool input streamed by the provider emits its arguments as they arrive and closes the call once: covered, `src/streaming/ag_ui.rs` `a_streamed_tool_input_sends_its_arguments_as_they_arrive_and_closes_the_call_once`
- a tool input that streamed no arguments sends an empty json object with its tool call: covered, `src/streaming/ag_ui.rs` `a_tool_input_that_streamed_no_arguments_sends_them_with_its_call`
- a tool input that never completed ends the call and reports it as failed: covered, `src/streaming/ag_ui.rs` `a_tool_input_that_never_completed_ends_the_call_as_failed`
- a tool input error for a call that never started emits nothing: covered, `src/streaming/ag_ui.rs` `a_tool_input_that_never_completed_ends_the_call_as_failed`
- a tool call without arguments streams an empty json object: covered, `src/streaming/ag_ui.rs` `a_multi_step_run_wraps_each_step_and_combines_their_usage`
- a non string tool result is encoded as json content: covered, `tests/tools.rs` `a_tool_may_return_text_or_json_and_any_error`
- a failed tool call streams its error as the result content: covered, `src/streaming/ag_ui.rs` `tool_results_carry_their_content_and_failures_carry_an_error`
- a failed tool call without an error message streams a default result content: unnecessary, a failed `ToolResult` always carries its reason in `result`
- a multi step run wraps each provider step in step events: covered, `src/streaming/ag_ui.rs` `a_multi_step_run_wraps_each_step_and_combines_their_usage`
- a paused run finishes with an interrupt outcome for each pending approval: out of scope, stage 2, tool approvals
- a paused run reports its interrupt outcome even when the stream later throws: out of scope, stage 2, tool approvals
- a resume the store rejects mid-stream ends the real stream with the mismatch code: out of scope, stage 2, tool approvals
- a pending approval without a reason omits the interrupt message: out of scope, stage 2, tool approvals
- a resumed run emits the approved tool result for the prior turn tool call: out of scope, stage 2, tool approvals
- a resumed run streams the replayed tool result without restating its call: out of scope, stage 2, tool approvals
- a rejected approval streams the rejection as the tool result content: out of scope, stage 2, tool approvals
- a failed tool call reports an error without marking it denied: covered, `src/streaming/ag_ui.rs` `tool_results_carry_their_content_and_failures_carry_an_error`
- a cited text stream emits a custom citation event: covered, `src/streaming/ag_ui.rs` `citations_and_provider_tools_become_custom_events`
- a url citation without a title omits only the title from the custom event: covered, `src/streaming/ag_ui.rs` `citations_and_provider_tools_become_custom_events`
- an unknown citation type is skipped instead of ending the run: unnecessary, `Citation` is one type, a cited URL, so there is no unknown kind to skip
- a provider hosted tool emits a custom provider tool event: covered, `src/streaming/ag_ui.rs` `citations_and_provider_tools_become_custom_events`
- events streamed after an error are dropped because the run has ended: covered, `src/streaming/ag_ui.rs` `a_provider_error_ends_the_run_and_drops_what_follows`
- the thread id adopts a conversation id surfaced after streaming begins: out of scope, stage 2, stored conversations
- a failed run emits a run error instead of a run finished event: covered, `src/streaming/ag_ui.rs` `a_provider_error_ends_the_run_and_drops_what_follows`
- a stream end after an error does not finish the run: covered, `src/streaming/ag_ui.rs` `a_provider_error_ends_the_run_and_drops_what_follows`
- an exception mid run is reported and emitted as a masked run error: covered, `tests/stream_responses.rs` `an_application_failure_streams_a_masked_error`
- a provider stream error followed by the loop exception emits a single run error: covered, `tests/stream_responses.rs` `a_provider_error_streams_as_a_run_error`
- an unexpected exception after a run error is still reported: unnecessary, an in-band provider error always arrives as an `Error` event followed by its own error, and the run reports any later failure, such as a failing listener, itself
- a faked multi step agent stream emits a well formed run: covered, `tests/stream_responses.rs` `an_ag_ui_stream_wraps_the_run_in_run_and_step_events`
- an exception before the run starts emits a masked run error within a started run: covered, `src/streaming/ag_ui.rs` `a_failure_before_the_run_started_emits_a_masked_error_within_a_started_run`

## `tests/Feature/Providers/CustomHeadersTest.php`

- configured headers are sent with provider requests: covered, `tests/anthropic_requests.rs` `a_configured_base_url_and_headers_are_used`
- configured headers override gateway default headers: covered, `tests/anthropic_requests.rs` `a_configured_base_url_and_headers_are_used`

## `tests/Feature/Gateway/Concerns/CreatesClientTest.php`

- configured headers override defaults case insensitively: covered, `tests/anthropic_requests.rs` `a_configured_base_url_and_headers_are_used`

## `tests/Feature/Providers/TextGenerationOptionsInToolLoopTest.php`

- openai temperature and max tokens are preserved in tool call follow up: out of scope, stage 4, other providers
- groq temperature and max tokens are preserved in tool call follow up: out of scope, stage 4, other providers

## `tests/Feature/Providers/TimeoutInToolLoopTest.php`

- openai timeout is preserved in tool call follow up: out of scope, stage 4, other providers
- anthropic timeout is preserved in tool call follow up: covered, `tests/custom_provider.rs` `the_timeout_is_sixty_seconds_unless_the_agent_or_the_prompt_says_otherwise`
- groq timeout is preserved in tool call follow up: out of scope, stage 4, other providers
- gemini timeout is preserved in tool call follow up: out of scope, stage 4, other providers

## `tests/Feature/Providers/Anthropic/AgentFakeTest.php`

- anthropic agent can be faked: covered, `tests/fakes.rs` `a_faked_agent_answers_in_order_then_with_a_placeholder`
- anthropic agent fake with closure: covered, `tests/fakes.rs` `a_fake_may_answer_each_prompt_with_a_closure_or_fail`
- anthropic agent fake with no predefined responses: covered, `tests/fakes.rs` `a_faked_agent_answers_in_order_then_with_a_placeholder`
- anthropic agent fake records prompts: covered, `tests/fakes.rs` `the_recorded_prompt_names_the_provider_and_model_it_ran_on`
- anthropic agent stream can be faked: covered, `tests/fakes.rs` `a_faked_stream_streams_the_reasoning_and_text_a_word_at_a_time`

## `tests/Feature/Providers/Anthropic/BaseUrlTest.php`

- anthropic requests use the configured base url: covered, `tests/anthropic_requests.rs` `a_configured_base_url_and_headers_are_used`
- anthropic requests fall back to the default base url: covered, `tests/anthropic_requests.rs` `the_request_carries_the_model_the_instructions_and_the_prompt`

## `tests/Feature/Providers/Anthropic/ErrorHandlingTest.php`

- http error response throws request exception: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- rate limit response throws rate limited exception: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- insufficient credit response throws insufficient credits exception: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- error in 200 response throws ai exception: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- 529 overloaded response throws provider overloaded exception: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- transient upstream errors fail over as overloaded: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`

## `tests/Feature/Providers/Anthropic/FileGatewayTest.php`

- get file sends correct request: out of scope, stage 5, files
- put file sends multipart upload: out of scope, stage 5, files
- put file forwards provider options into the multipart upload: out of scope, stage 5, files
- delete file sends correct request: out of scope, stage 5, files
- delete file encodes the id as a single path segment: out of scope, stage 5, files

## `tests/Feature/Providers/Anthropic/MessageMappingTest.php`

- user message maps to anthropic format: covered, `tests/anthropic_requests.rs` `the_request_carries_the_model_the_instructions_and_the_prompt`
- tool result follow up maps assistant and tool result messages: covered, `tests/anthropic_responses.rs` `a_tool_call_runs_the_tool_and_sends_its_result_in_a_follow_up`
- failed tool result is flagged as an error: covered, `tests/agents.rs` `a_failed_tool_result_in_the_conversation_is_flagged_as_an_error`
- failed tool result from a stored conversation is flagged as an error: out of scope, stage 2, stored conversations
- local image attachment without explicit mime type detects mime from file: out of scope, stage 2, attachments
- base64 pdf document maps to document content block: out of scope, stage 2, attachments
- base64 text document maps to text source block: out of scope, stage 2, attachments
- stored text document maps to text source block: out of scope, stage 2, attachments
- base64 text document that is not plain text is sent as plain text: out of scope, stage 2, attachments
- local text document maps to text source block: out of scope, stage 2, attachments
- uploaded text file maps to text source block: out of scope, stage 2, attachments
- uploaded text file that is not plain text is sent as plain text: out of scope, stage 2, attachments
- json document is sent as plain text: out of scope, stage 2, attachments
- document that is neither pdf nor plain text is rejected before sending: out of scope, stage 2, attachments
- yaml document is sent as plain text: out of scope, stage 2, attachments
- pdf document without a mime type is detected from its bytes: out of scope, stage 2, attachments
- remote pdf document is sent as a url source: out of scope, stage 2, attachments
- remote text document is fetched and inlined because a url source is pdf only: out of scope, stage 2, attachments
- stored document carries its filename as the document title: out of scope, stage 2, attachments
- document attachment provider options are forwarded to the content block: out of scope, stage 2, attachments
- image attachment provider options are forwarded to the content block: out of scope, stage 2, attachments
- attachment provider options resolve from a closure scoped to the provider: out of scope, stage 2, attachments
- attachment provider options do not overwrite the content block structure: out of scope, stage 2, attachments
- uploaded pdf file maps to document content block: out of scope, stage 2, attachments
- empty tool arguments serialize as object on assistant replay: covered, `tests/agents.rs` `a_conversation_with_tool_calls_is_rebuilt_for_the_provider`
- non-empty tool arguments preserve shape on assistant replay: covered, `tests/agents.rs` `a_failed_tool_result_in_the_conversation_is_flagged_as_an_error`
- assistant message with replay blocks is replayed verbatim preserving order: covered, `tests/anthropic_responses.rs` `a_paused_turn_continues_with_its_answer_replayed`
- parsed response populates replay blocks on the assistant message: covered, `tests/anthropic_responses.rs` `thinking_is_replayed_verbatim_with_its_signature`
- assistant message produced by parser round-trips through mapping with server blocks intact: covered, `tests/anthropic_responses.rs` `a_paused_turn_continues_with_its_answer_replayed`
- assistant message without replay blocks falls back to text plus tool calls rebuild: covered, `tests/agents.rs` `a_conversation_with_tool_calls_is_rebuilt_for_the_provider`
- thinking and redacted_thinking blocks are preserved on replay: covered, `tests/anthropic_responses.rs` `thinking_is_replayed_verbatim_with_its_signature`
- system instructions are not in messages array: covered, `tests/anthropic_requests.rs` `the_request_carries_the_model_the_instructions_and_the_prompt`
- another provider reasoning on a replayed tool call is dropped rather than rebuilt as a thinking block: covered, `tests/agents.rs` `a_failed_tool_result_in_the_conversation_is_flagged_as_an_error`

## `tests/Feature/Providers/Anthropic/OnDemandProviderTest.php`

- prompts use an on-demand provider passed on its own: covered, `tests/anthropic_requests.rs` `a_runtime_provider_brings_its_own_key_url_and_headers`
- prompts fail over between on-demand providers: out of scope, stage 2, failover
- an agent provider method rebuilds its on-demand provider on the queue worker: out of scope, stage 2, queueing
- a queued prompt fails clearly when its on-demand provider was built at the call site: out of scope, stage 2, queueing
- a queued prompt rebuilds an on-demand provider built at the call site: out of scope, stage 2, queueing
- a serialized on-demand provider keeps its key out of the payload: out of scope, stage 2, queueing
- a serialized configured provider travels by name: out of scope, stage 2, queueing

## `tests/Feature/Providers/Anthropic/PromptCacheTest.php`

- cache instructions attribute converts instructions to a cached block: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- cache tool definitions attribute stamps the last tool: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- both targets may be cached together: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- the synthetic structured output tool receives the breakpoint: out of scope, stage 2, structured output
- an agent without cache attributes leaves the payload untouched: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- provider options still merge alongside cache attributes: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- a target may request the extended ttl: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- an omitted ttl uses the provider default: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- a longer instructions ttl requires the tools cache to use the same ttl: covered, `tests/anthropic_requests.rs` `a_longer_cache_may_not_follow_a_shorter_one`
- a longer automatic cache ttl requires explicit breakpoints to use the same ttl: covered, `tests/anthropic_requests.rs` `a_longer_cache_may_not_follow_a_shorter_one`
- breakpoints survive provider options that override the same keys: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- the tools breakpoint skips deferred tools: out of scope, stage 2, deferred tools and tool search
- the tools target is a no-op when the request carries no tools: covered, `tests/anthropic_requests.rs` `cache_settings_mark_the_instructions_and_the_last_tool`
- the streaming path stamps the same breakpoints: covered, `tests/anthropic_requests.rs` `a_streamed_request_carries_the_same_breakpoints`

## `tests/Feature/Providers/Anthropic/ProviderOptionsTest.php`

- provider options are included in anthropic request body: covered, `tests/anthropic_requests.rs` `provider_options_are_sent_in_every_step_and_win_over_the_drivers_fields`
- request body does not contain provider options when agent does not implement interface: covered, `tests/anthropic_requests.rs` `provider_options_are_sent_in_every_step_and_win_over_the_drivers_fields`
- provider options are persisted in tool call follow up requests: covered, `tests/anthropic_requests.rs` `provider_options_are_sent_in_every_step_and_win_over_the_drivers_fields`

## `tests/Feature/Providers/Anthropic/ProviderToolCallsTest.php`

- server tool use and result blocks land on the step keyed by the tool use: out of scope, stage 5, provider tools
- text before and after a server tool is separated by a blank line while citation-split text stays joined: covered, `tests/anthropic_responses.rs` `text_around_a_provider_tool_is_set_apart_and_citations_are_collected`
- text around a redacted thinking block is not separated: covered, `tests/anthropic_responses.rs` `thinking_blocks_become_the_reasoning_and_redacted_thinking_adds_none`
- text after a server tool is not separated when the model already ended the line: covered, `tests/anthropic_responses.rs` `text_around_a_provider_tool_is_set_apart_and_citations_are_collected`

## `tests/Feature/Providers/Anthropic/RawResponseTest.php`

- text responses expose the raw http response: covered, `tests/anthropic_responses.rs` `the_raw_http_response_of_each_step_is_kept`
- structured responses expose the raw http response: out of scope, stage 2, structured output
- tool call loops expose the raw http response of the final step: covered, `tests/anthropic_responses.rs` `the_raw_http_response_of_each_step_is_kept`
- each step exposes the raw http response of its own request: covered, `tests/anthropic_responses.rs` `the_raw_http_response_of_each_step_is_kept`
- agent prompted event exposes the raw http response: unnecessary, `AgentPrompted` holds the very `AgentResponse` the prompt returns, so its `raw()` is the one `the_raw_http_response_of_each_step_is_kept` checks
- streamed responses have a null raw http response: covered, `tests/events.rs` `a_stream_dispatches_its_events_once_it_ends`
- responses discard the raw http response when serialized: out of scope, stage 2, queueing

## `tests/Feature/Providers/Anthropic/ReasoningTest.php`

- prompt reads thinking blocks off the response: covered, `tests/anthropic_responses.rs` `thinking_blocks_become_the_reasoning_and_redacted_thinking_adds_none`
- prompt separates each thinking block with a blank line: covered, `tests/anthropic_responses.rs` `thinking_blocks_become_the_reasoning_and_redacted_thinking_adds_none`
- redacted thinking contributes no reasoning text: covered, `tests/anthropic_responses.rs` `thinking_blocks_become_the_reasoning_and_redacted_thinking_adds_none`

## `tests/Feature/Providers/Anthropic/RequestMappingTest.php`

- request includes model and messages: covered, `tests/anthropic_requests.rs` `the_request_carries_the_model_the_instructions_and_the_prompt`
- system instructions are sent as top level system field: covered, `tests/anthropic_requests.rs` `the_request_carries_the_model_the_instructions_and_the_prompt`
- max tokens defaults to 64000: covered, `tests/anthropic_requests.rs` `the_request_carries_the_model_the_instructions_and_the_prompt`
- only temperature is sent when temperature and top_p are both set: covered, `tests/anthropic_requests.rs` `temperature_wins_over_top_p_and_only_models_that_accept_them_get_them`
- top_p is sent when temperature is not set: covered, `tests/anthropic_requests.rs` `temperature_wins_over_top_p_and_only_models_that_accept_them_get_them`
- temperature and top_p are dropped for models that reject sampling parameters: covered, `tests/anthropic_requests.rs` `temperature_wins_over_top_p_and_only_models_that_accept_them_get_them`
- temperature and top_p are excluded when not set: covered, `tests/anthropic_requests.rs` `the_request_carries_the_model_the_instructions_and_the_prompt`
- tools with structured output use tool choice any when native structured output is disabled: out of scope, stage 2, structured output
- request without tools excludes tool fields: covered, `tests/anthropic_requests.rs` `the_request_carries_the_model_the_instructions_and_the_prompt`
- request sends correct authentication headers: covered, `tests/anthropic_requests.rs` `the_request_authenticates_with_the_api_key_and_version`
- request omits the api key header when no key is configured: covered, `tests/anthropic_requests.rs` `the_request_has_no_api_key_header_without_a_key`
- structured output uses native output_config by default: out of scope, stage 2, structured output
- native structured output keeps its format when provider options set output_config: out of scope, stage 2, structured output
- native structured output strips unsupported constraints and folds them into descriptions: out of scope, stage 2, structured output
- structured output falls back to the synthetic tool when native structured output is disabled: out of scope, stage 2, structured output
- structured output with thinking uses auto tool choice when native structured output is disabled: out of scope, stage 2, structured output
- native structured response is correctly parsed: out of scope, stage 2, structured output
- synthetic tool structured response is correctly parsed when native structured output is disabled: out of scope, stage 2, structured output
- response text is correctly parsed: covered, `tests/anthropic_responses.rs` `the_text_and_usage_are_read_from_the_response`
- response usage is correctly parsed: covered, `tests/anthropic_responses.rs` `the_text_and_usage_are_read_from_the_response`
- reports no reasoning tokens when the response omits the breakdown: covered, `tests/anthropic_responses.rs` `a_response_without_cache_or_reasoning_details_reports_none`
- required tool choice maps to any: out of scope, stage 2, tool choice, which comes with structured output
- required tool choice can be set via attribute: out of scope, stage 2, tool choice, which comes with structured output
- named tool choice maps to a specific tool: out of scope, stage 2, tool choice, which comes with structured output
- none tool choice prevents tool calls: out of scope, stage 2, tool choice, which comes with structured output
- native structured output honors the tool choice: out of scope, stage 2, tool choice, which comes with structured output
- forcing a tool while thinking is enabled throws: out of scope, stage 2, tool choice, which comes with structured output

## `tests/Feature/Providers/Anthropic/StreamingTest.php`

- streaming emits text events: covered, `tests/anthropic_streaming.rs` `streaming_emits_the_text_and_one_stream_end_with_the_usage`
- streaming reports the text blocks of one step as a single message: covered, `src/anthropic/stream.rs` `text_blocks_split_around_a_citation_stay_one_message`
- streaming keeps a thinking block out of the message the step's text belongs to: covered, `tests/anthropic_streaming.rs` `a_thinking_block_streams_as_reasoning_outside_the_message`
- streaming handles tool calls: covered, `tests/anthropic_streaming.rs` `a_streamed_tool_call_streams_its_input_runs_the_tool_and_continues`
- streaming emits the tool input as it arrives, before the tool call: covered, `tests/anthropic_streaming.rs` `a_streamed_tool_call_streams_its_input_runs_the_tool_and_continues`
- streaming fails a tool call the length limit cut off instead of calling it: covered, `tests/anthropic_streaming.rs` `a_tool_call_the_token_limit_cut_off_is_reported_instead_of_called`
- streaming reuses the code execution container on the follow up request: out of scope, stage 5, provider tools
- streaming runs tool calls when the message ends with end_turn: covered, `tests/anthropic_streaming.rs` `tool_calls_run_when_a_streamed_message_ends_with_end_turn`
- streaming handles thinking blocks: covered, `tests/anthropic_streaming.rs` `a_thinking_block_streams_as_reasoning_outside_the_message`
- streaming handles server tool use: covered, `tests/anthropic_streaming.rs` `provider_tools_and_their_citations_stream_as_events`
- streaming handles provider tool results: covered, `tests/anthropic_streaming.rs` `provider_tools_and_their_citations_stream_as_events`
- streaming pause_turn triggers follow-up stream with assistant replayed: covered, `tests/anthropic_streaming.rs` `a_paused_streamed_turn_continues_and_sets_its_text_apart`
- streaming replays text blocks around a server tool without the separator: covered, `tests/anthropic_streaming.rs` `a_paused_streamed_turn_continues_and_sets_its_text_apart`
- streaming does not separate text after a server tool when the model already ended the line: covered, `src/anthropic/stream.rs` `a_continued_turn_sets_text_apart_only_after_a_provider_tool`
- streaming continues a paused step that ran no tools without a separator: covered, `src/anthropic/stream.rs` `a_continued_turn_sets_text_apart_only_after_a_provider_tool`
- streaming separates text resumed after a paused server tool: covered, `tests/anthropic_streaming.rs` `a_paused_streamed_turn_continues_and_sets_its_text_apart`
- streaming separates text resumed after a turn paused twice: covered, `src/anthropic/stream.rs` `a_continued_turn_sets_text_apart_only_after_a_provider_tool`
- streaming error event stops stream: covered, `tests/anthropic_streaming.rs` `an_error_event_ends_the_stream_with_the_usage_so_far`
- streaming error keeps the usage reported before it: covered, `tests/anthropic_streaming.rs` `an_error_event_ends_the_stream_with_the_usage_so_far`
- streaming error after a message delta keeps its cumulative usage: covered, `src/anthropic/stream.rs` `an_error_carries_the_usage_reported_before_it`
- streaming error before any usage reports none: covered, `src/anthropic/stream.rs` `an_error_carries_the_usage_reported_before_it`
- streaming captures input tokens from message start: covered, `tests/anthropic_streaming.rs` `streaming_emits_the_text_and_one_stream_end_with_the_usage`
- streaming prefers the cumulative usage reported on message delta: covered, `tests/anthropic_streaming.rs` `the_usage_of_a_message_delta_counts_the_whole_message`
- streaming tool loop emits a single stream end with accumulated usage: covered, `tests/anthropic_streaming.rs` `a_streamed_tool_call_streams_its_input_runs_the_tool_and_continues`
- streaming finish reason maps correctly: covered, `src/anthropic/response.rs` `stop_reasons_map_to_finish_reasons`
- streaming emits a citation for a fetched url: covered, `tests/anthropic_streaming.rs` `provider_tools_and_their_citations_stream_as_events`
- streaming skips citations for a failed fetch: covered, `src/anthropic/response.rs` `a_failed_fetch_cites_nothing`
- streaming emits one citation per cited web search source: covered, `tests/anthropic_streaming.rs` `provider_tools_and_their_citations_stream_as_events`

## `tests/Feature/Providers/Anthropic/ToolApprovalGuardTest.php`

- a gated tool on a non-conversational agent throws when it pauses: out of scope, stage 2, tool approvals
- a gated tool on a non-conversational agent throws before streaming a pause to the client: out of scope, stage 2, tool approvals
- a gated tool pauses instead of throwing when the client replays history, even on the first turn: out of scope, stage 2, tool approvals
- a stateless pause resumes from client-replayed history when approved: out of scope, stage 2, tool approvals
- a gated tool on a conversational agent pauses ownerless instead of throwing: out of scope, stage 2, tool approvals
- a non-resumable pause runs its step, then throws: out of scope, stage 2, tool approvals

## `tests/Feature/Providers/Anthropic/ToolCallLoopTest.php`

- tool calls trigger follow up request: covered, `tests/anthropic_responses.rs` `a_tool_call_runs_the_tool_and_sends_its_result_in_a_follow_up`
- tool calls run when the message ends with end_turn: covered, `tests/anthropic_responses.rs` `tools_run_when_the_message_ends_with_end_turn_but_not_with_max_tokens`
- the code execution container is reused by the follow up request: out of scope, stage 5, provider tools
- the code execution container is reused when a paused turn resumes: out of scope, stage 5, provider tools
- a container set with provider options carries over to the follow up request: out of scope, stage 5, provider tools
- tool calls do not run when the message ends with max_tokens: covered, `tests/anthropic_responses.rs` `tools_run_when_the_message_ends_with_end_turn_but_not_with_max_tokens`
- server_tool_use input is serialized as object on follow-up replay: covered, `tests/anthropic_responses.rs` `a_paused_turn_continues_with_its_answer_replayed`
- pause_turn resumes when last block is text following a web_search_tool_result: covered, `tests/anthropic_responses.rs` `a_paused_turn_continues_with_its_answer_replayed`
- full compose: pause_turn + server_tool_use replay with input cast and block order preserved: covered, `tests/anthropic_responses.rs` `a_paused_turn_continues_with_its_answer_replayed`
- max steps limits tool call depth: covered, `tests/anthropic_responses.rs` `max_steps_limits_how_deep_the_tool_loop_goes`

## `tests/Feature/Providers/Anthropic/ToolMappingTest.php`

- tool parameters are not wrapped in schema definition: covered, `tests/anthropic_requests.rs` `tools_are_sent_with_their_description_and_input_schema`
- tool with a name() method emits the declared name: covered, `tests/anthropic_requests.rs` `tools_are_sent_with_their_description_and_input_schema`
- streamed requests stream function tool input eagerly but leave provider tools alone: covered, `tests/anthropic_requests.rs` `a_streamed_request_asks_for_a_stream_and_eager_tool_input`
- tool with Strict attribute sends strict true: out of scope, stage 2, structured output
- tool without Strict attribute omits strict: covered, `tests/anthropic_requests.rs` `tools_are_sent_with_their_description_and_input_schema`
- strict tool schemas drop keywords anthropic strict mode rejects: out of scope, stage 2, structured output
- strict tools are sent as regular tools when native structured output is disabled: out of scope, stage 2, structured output
- web search tool sends allowed_domains: out of scope, stage 5, provider tools
- web search tool forwards anthropic provider options into the tool payload: out of scope, stage 5, provider tools
- web search tool sends user_location when location is set: out of scope, stage 5, provider tools
- web search tool omits user_location when no location set: out of scope, stage 5, provider tools
- web fetch tool sends allowed_domains: out of scope, stage 5, provider tools
- web fetch tool omits max_uses when none is set: out of scope, stage 5, provider tools
- web fetch tool forwards provider options: out of scope, stage 5, provider tools
- web fetch tool result surfaces the fetched url as a citation: covered, `tests/anthropic_responses.rs` `text_around_a_provider_tool_is_set_apart_and_citations_are_collected`
- web fetch tool result skips citations for a failed fetch: covered, `tests/anthropic_responses.rs` `text_around_a_provider_tool_is_set_apart_and_citations_are_collected`
- web search reports only the sources the answer cites: covered, `tests/anthropic_responses.rs` `text_around_a_provider_tool_is_set_apart_and_citations_are_collected`
- web fetch tool forwards a custom max_uses: out of scope, stage 5, provider tools
- empty schema still includes input schema with type object: covered, `tests/anthropic_requests.rs` `tools_are_sent_with_their_description_and_input_schema`
- code execution tool sends dated type and name: out of scope, stage 5, provider tools

## `tests/Feature/Providers/Anthropic/ToolSearchTest.php`

- an agent with a ToolSearch tool emits the regex tool search entry and defers its nested tools: out of scope, stage 2, deferred tools and tool search

## `tests/Feature/UiMessageTest.php`

- a user UI message becomes a user message: out of scope, stage 3, reading chat input for the web chat
- an assistant UI message becomes an assistant message: out of scope, stage 3, reading chat input for the web chat
- a data url file part becomes a base64 attachment: out of scope, stage 3, reading chat input for the web chat
- an http file part becomes a remote attachment by media type: out of scope, stage 3, reading chat input for the web chat
- video file parts become video attachments: out of scope, stage 3, reading chat input for the web chat
- malformed file parts are skipped: out of scope, stage 3, reading chat input for the web chat
- reasoning and step parts are ignored while tool parts become tool calls: out of scope, stage 3, reading chat input for the web chat
- settled assistant tool parts also become tool result messages: out of scope, stage 3, reading chat input for the web chat
- unknown roles are skipped when converting a message list: out of scope, stage 3, reading chat input for the web chat
- a system UI message is rejected: out of scope, stage 3, reading chat input for the web chat
- a full useChat conversation maps through fromUiMessages: out of scope, stage 3, reading chat input for the web chat
- a useChat delta streams through a remembered conversation: out of scope, stage 3, reading chat input for the web chat
- a streamed response renders as a v1 UI message stream: covered, `tests/stream_responses.rs` `a_vercel_stream_is_one_message_of_steps_ended_by_done`
- the newest user message becomes the prompt and the rest becomes history: out of scope, stage 3, reading chat input for the web chat
- a chat may be created from the request itself: out of scope, stage 3, reading chat input for the web chat
- approval responses on the trailing assistant message become decisions: out of scope, stage 3, reading chat input for the web chat
- history keeps the trailing assistant message on a resume turn: out of scope, stage 3, reading chat input for the web chat
- approval responses are still resolved when a user message rides the same submit: out of scope, stage 3, reading chat input for the web chat
- settled tool parts yield no decisions even when they retain an approval response: out of scope, stage 3, reading chat input for the web chat
- a non-iterable messages payload creates an empty chat: out of scope, stage 3, reading chat input for the web chat
- unanswered approval requests yield no decisions: out of scope, stage 3, reading chat input for the web chat
- a resume turn continues the trailing assistant message: out of scope, stage 3, reading chat input for the web chat
- a trailing user message continues no message: out of scope, stage 3, reading chat input for the web chat
- a chat prompts an agent directly: out of scope, stage 3, reading chat input for the web chat
- messages become text UI message arrays: out of scope, stage 3, reading chat input for the web chat
- conversation message models keep their stored id: out of scope, stage 3, reading chat input for the web chat
- conversation message models hydrate stored reasoning before text: out of scope, stage 3, reading chat input for the web chat
- conversation message models hydrate the reasoning of every step: out of scope, stage 3, reading chat input for the web chat
- stored provider tool calls hydrate as the custom parts the stream emitted: out of scope, stage 3, reading chat input for the web chat
- a completed tool turn hydrates as a settled tool part instead of a blank bubble: out of scope, stage 3, reading chat input for the web chat
- a paused turn hydrates its approval state: out of scope, stage 3, reading chat input for the web chat
- a denied tool call hydrates as output-denied: out of scope, stage 3, reading chat input for the web chat
- assistant and tool result message objects pair into settled tool parts: out of scope, stage 3, reading chat input for the web chat
- attachments hydrate as file parts: out of scope, stage 3, reading chat input for the web chat
- stored attachments inline as data urls and provider files are skipped: out of scope, stage 3, reading chat input for the web chat

## `tests/Feature/AgentUserInteractionMessageTest.php`

- a user message becomes a user message: out of scope, stage 3, reading chat input for the web chat
- text content parts join into the message content: out of scope, stage 3, reading chat input for the web chat
- url content sources become remote attachments: out of scope, stage 3, reading chat input for the web chat
- data content sources become base64 attachments: out of scope, stage 3, reading chat input for the web chat
- malformed content parts are skipped: out of scope, stage 3, reading chat input for the web chat
- an assistant message keeps its text and tool calls: out of scope, stage 3, reading chat input for the web chat
- a tool message becomes a tool result message: out of scope, stage 3, reading chat input for the web chat
- tool messages are named from the tool call they settle: out of scope, stage 3, reading chat input for the web chat
- a tool error becomes the tool result: out of scope, stage 3, reading chat input for the web chat
- a tool message restores the provider result id on the call it settles: out of scope, stage 3, reading chat input for the web chat
- a tool message with a blank or non-string id leaves both result ids empty: out of scope, stage 3, reading chat input for the web chat
- system and developer messages are skipped and malformed tool messages are dropped: out of scope, stage 3, reading chat input for the web chat
- a system message is rejected when converted on its own: out of scope, stage 3, reading chat input for the web chat
- the newest user message becomes the prompt and the rest becomes history: out of scope, stage 3, reading chat input for the web chat
- a chat may be created from the request itself: out of scope, stage 3, reading chat input for the web chat
- malformed run input is tolerated rather than rejected: out of scope, stage 3, reading chat input for the web chat
- the chat provides the protocol carrying the request identity: out of scope, stage 3, reading chat input for the web chat
- malformed protocol identities are ignored: out of scope, stage 3, reading chat input for the web chat
- a chat prompts an agent directly: out of scope, stage 3, reading chat input for the web chat
- an attachment on the newest user message rides the prompt: out of scope, stage 3, reading chat input for the web chat
- resolved resume entries become approvals and rejections: out of scope, stage 3, reading chat input for the web chat
- a new user prompt cannot bypass the pending approvals: out of scope, stage 3, reading chat input for the web chat
- a trailing user message on a resume stays in history: out of scope, stage 3, reading chat input for the web chat
- a replayed resume entry is idempotent: out of scope, stage 3, reading chat input for the web chat
- malformed resume entries are skipped rather than rejected: out of scope, stage 3, reading chat input for the web chat
- a malformed resume cannot become a new user prompt: out of scope, stage 3, reading chat input for the web chat
- a generator of stored messages hydrates both messages and interrupts: out of scope, stage 3, reading chat input for the web chat
- stored text messages become AG-UI messages: out of scope, stage 3, reading chat input for the web chat
- a completed tool turn hydrates as tool calls and tool messages: out of scope, stage 3, reading chat input for the web chat
- a folded approval turn hydrates its resolved result after the message that called it: out of scope, stage 3, reading chat input for the web chat
- a non string tool result is encoded as json: out of scope, stage 3, reading chat input for the web chat
- a denied tool call hydrates as a tool error: out of scope, stage 3, reading chat input for the web chat
- a failed tool call hydrates as a tool error without the denied flag: out of scope, stage 3, reading chat input for the web chat
- a paused turn hydrates its pending approvals as interrupts: out of scope, stage 3, reading chat input for the web chat
- message objects hydrate alongside conversation models: out of scope, stage 3, reading chat input for the web chat
- attachments hydrate as multimodal content parts: out of scope, stage 3, reading chat input for the web chat
- stored attachments inline as data and provider files are skipped: out of scope, stage 3, reading chat input for the web chat
- a data attachment without a mime type is skipped: out of scope, stage 3, reading chat input for the web chat
- a hydrated conversation round trips back into messages: out of scope, stage 3, reading chat input for the web chat
- a CopilotKit HttpAgent run input parses into a chat: out of scope, stage 3, reading chat input for the web chat

## `tests/Unit/Gateway/Concerns/ParsesServerSentEventsTest.php`

- reads stream byte by byte to prevent event batching: unnecessary, the framework's `StreamedResponse::events()` reads server-sent events as they arrive; the HTTP client owns that parsing
- yields each event before reading next events data: unnecessary, the framework's `StreamedResponse::events()` reads server-sent events as they arrive; the HTTP client owns that parsing

## `tests/Unit/Gateway/FindToolTest.php`

- finds a top-level tool by name: covered, `tests/tools.rs` `runtime_tools_replace_the_agents_tools`
- finds a tool nested inside a ToolSearch tool: out of scope, stage 2, deferred tools and tool search
- returns null when the tool is not present anywhere: covered, `tests/tools.rs` `calling_a_tool_the_agent_lacks_fails_the_run`

## `tests/Unit/Gateway/InvokesToolsTest.php`

- each tool invocation reports against the context it was given: covered, `tests/events.rs` `each_step_and_tool_call_of_a_run_dispatches_events`
- the invoking and invoked events share a tool invocation id: covered, `tests/events.rs` `each_step_and_tool_call_of_a_run_dispatches_events`
- only the tool handler itself can fail a tool invocation: covered, `tests/events.rs` `a_failing_listener_fails_the_run_rather_than_the_tool`
- a listener that throws is not reported as a tool failure: covered, `tests/events.rs` `a_failing_listener_fails_the_run_rather_than_the_tool`
- a failing tool handler is reported as a tool failure and rethrown wrapped so the loop can recognize it: covered, `tests/events.rs` `a_failing_tool_dispatches_tool_failed_and_the_run_continues`
- tool events carry the wall time spent in the handler: unnecessary, `ToolInvoked` and `ToolFailed` have a `duration` field, which the type requires
- a tool invocation without a run context is silent: unnecessary, a tool only runs within a run, which always dispatches its events

## `tests/Unit/Gateway/TextGenerationLoopTest.php`

- it pauses gated tool calls without executing them while running ungated calls immediately: out of scope, stage 2, tool approvals
- it resumes a mixed batch of approved, edited, and rejected calls: out of scope, stage 2, tool approvals
- mismatched or stale approval decisions are rejected: out of scope, stage 2, tool approvals
- it emits streamed approval requests without executing gated tools: out of scope, stage 2, tool approvals
- it fails a streamed tool input that the step never called: covered, `tests/anthropic_streaming.rs` `a_tool_call_the_token_limit_cut_off_is_reported_instead_of_called`
- it fails an unfinished tool input once, in the step that started it: covered, `tests/anthropic_streaming.rs` `a_tool_call_the_token_limit_cut_off_is_reported_instead_of_called`
- it does not fail a streamed tool input when the step errors: covered, `tests/anthropic_streaming.rs` `a_provider_error_mid_tool_input_fails_the_step_without_reporting_the_input`
- it resumes a paused step running only the still-pending gated call: out of scope, stage 2, tool approvals
- a bare rejection stops the loop without another model call: out of scope, stage 2, tool approvals
- a gated tool with approval disabled executes without pausing: out of scope, stage 2, tool approvals
- a bare rejection beside an approved call records the executed result and stops the loop: out of scope, stage 2, tool approvals
- a streamed bare rejection stops the loop even beside an approved call: out of scope, stage 2, tool approvals
- a gate that has relaxed since the pause can still be resumed: out of scope, stage 2, tool approvals
- a relaxed gate with no decision fails closed instead of auto-running the tool: out of scope, stage 2, tool approvals
- a resumed mixed batch merges its results into the pause turn answering message: out of scope, stage 2, tool approvals
- a plain generation settles abandoned pauses before calling the model, each keeping its own placeholder: out of scope, stage 2, tool approvals
- a default decision approves every gated call while an explicit decision overrides it: out of scope, stage 2, tool approvals
- a default decision does not excuse decisions for unknown tool calls: out of scope, stage 2, tool approvals
- a streamed default rejection marks the tool results as unsuccessful: out of scope, stage 2, tool approvals
- it does not execute tool calls on the final generation step: covered, `tests/anthropic_responses.rs` `max_steps_limits_how_deep_the_tool_loop_goes`
- it preserves the exhausted result for unknown tools without the repair attribute: covered, `tests/tools.rs` `an_unknown_tool_on_the_final_step_is_reported_as_not_run`
- it holds stream end until the streamed tool loop is complete: covered, `tests/anthropic_streaming.rs` `a_streamed_tool_call_streams_its_input_runs_the_tool_and_continues`
- it does not execute streamed tool calls on the final step: covered, `tests/anthropic_responses.rs` `max_steps_limits_how_deep_the_tool_loop_goes`
- it clamps non-positive maxSteps to at least one turn: covered, `tests/custom_provider.rs` `a_run_always_sends_at_least_one_step`
- it accumulates streamed usage across multi-step turns: covered, `tests/anthropic_streaming.rs` `a_streamed_tool_call_streams_its_input_runs_the_tool_and_continues`
- it throws when generation tool calls do not match local tools: covered, `tests/tools.rs` `calling_a_tool_the_agent_lacks_fails_the_run`
- it throws when streaming tool calls do not match local tools: covered, `tests/tools.rs` `a_streamed_call_of_a_tool_the_agent_lacks_fails_the_stream`
- it repairs missing generation tool calls for agents with the repair attribute: covered, `tests/tools.rs` `an_agent_that_repairs_tool_calls_tells_the_model_which_tools_exist`
- it budgets an implicit step for a repaired tool call: covered, `tests/tools.rs` `an_agent_that_repairs_tool_calls_tells_the_model_which_tools_exist`
- it executes local tools when provider-hosted tools are also registered: out of scope, stage 5, provider tools
- it repairs missing streamed tool calls for agents with the repair attribute: covered, `tests/tools.rs` `an_agent_that_repairs_tool_calls_tells_the_model_which_tools_exist`
- it reports no available tools while repairing missing tool calls: covered, `src/tools.rs` `the_names_of_no_tools_are_none`
- it throws when an approved tool is unavailable despite the repair attribute: out of scope, stage 2, tool approvals
- it throws when a turn completes without a step response: covered, `tests/custom_provider.rs` `a_stream_that_ends_before_its_step_finishes_fails`
- it yields the error and then throws it when a turn errors without a stream end: covered, `tests/anthropic_streaming.rs` `an_error_event_ends_the_stream_with_the_usage_so_far`
- it sends the deferred tools as regular tools when the provider does not support tool search: out of scope, stage 2, deferred tools and tool search
- it sends the deferred tools as regular tools on a streamed generation when the provider does not support tool search: out of scope, stage 2, deferred tools and tool search
- it drops provider tools the provider does not support before calling the gateway: out of scope, stage 5, provider tools
- it rejects more than one tool search wrapper on a supporting provider: out of scope, stage 2, deferred tools and tool search
- it allows a single tool search wrapper on a supporting provider: out of scope, stage 2, deferred tools and tool search
- it preserves the generation loop protected extension signatures: unnecessary, it guards PHP subclasses of the loop; the Rust loop is no extension point
- an approval resume settles an earlier abandoned pause: out of scope, stage 2, tool approvals
- a gated tool call on the final step pauses instead of being exhausted: out of scope, stage 2, tool approvals
- a pre-validated streamed resume executes the approved tool exactly once: out of scope, stage 2, tool approvals
- a sub-agent reports its output before the tool result it settles on: out of scope, stage 2, sub-agents
- a sub-agent reports its output again once it has written enough of it: out of scope, stage 2, sub-agents
- a sub-agent writing a tool input does not report its unchanged output again: out of scope, stage 2, sub-agents
- preliminary output joins the text of separate sub-agent steps the way the final result does: out of scope, stage 2, sub-agents
- a sub-agent runs synchronously through the non-streaming loop: out of scope, stage 2, sub-agents
- a structured sub-agent answers through a regular prompt in the streamed loop: out of scope, stage 2, sub-agents
- a sub-agent is not executed on the final streamed step: out of scope, stage 2, sub-agents
- multiple sub-agent calls report their output under their own tool call ids: out of scope, stage 2, sub-agents
- tool invocation events fire around a sub-agent in the streamed loop: out of scope, stage 2, sub-agents
- a sub-agent names the tool call it was delegated from for the whole of its run: out of scope, stage 2, sub-agents
- a gated tool pauses the streamed loop while a sub-agent still reports its output: out of scope, stage 2, sub-agents

## `tests/Unit/Gateway/TextGenerationOptionsTest.php`

- normalizes a string driver name to a Lab enum so the documented match idiom works: unnecessary, the driver reaches `provider_options` as a `&str`, and the method has a default; there is no enum to normalize to
- accepts a Lab enum directly without re-normalizing: unnecessary, the driver reaches `provider_options` as a `&str`, and the method has a default; there is no enum to normalize to
- passes the raw string through when it does not match any Lab case: unnecessary, the driver reaches `provider_options` as a `&str`, and the method has a default; there is no enum to normalize to
- returns null when the agent does not implement HasProviderOptions: unnecessary, the driver reaches `provider_options` as a `&str`, and the method has a default; there is no enum to normalize to

## `tests/Unit/Gateway/Anthropic/AnthropicSchemaSanitizerTest.php`

- strips numeric constraints and folds them into the description: out of scope, stage 2, structured output
- strips multipleOf and exclusive bounds: out of scope, stage 2, structured output
- drops non numeric exclusive bounds without describing a wrong bound: out of scope, stage 2, structured output
- strips string length constraints with correct pluralization: out of scope, stage 2, structured output
- strips pattern and folds it into the description: out of scope, stage 2, structured output
- strips maxItems and folds it into the description: out of scope, stage 2, structured output
- clamps minItems greater than one down to one: out of scope, stage 2, structured output
- leaves supported minItems values untouched: out of scope, stage 2, structured output
- strips uniqueItems and notes it when true: out of scope, stage 2, structured output
- strips unsupported formats but keeps supported ones: out of scope, stage 2, structured output
- strips object constraints and folds them into the description: out of scope, stage 2, structured output
- strips array constraints beyond a supported minItems: out of scope, stage 2, structured output
- strips subschema and annotation keywords without describing them: out of scope, stage 2, structured output
- forces additionalProperties to false: out of scope, stage 2, structured output
- leaves keywords outside the rejected set untouched: out of scope, stage 2, structured output
- keeps an enum of scalars but folds a complex enum into the description: out of scope, stage 2, structured output
- rewrites a union type into anyOf branches: out of scope, stage 2, structured output
- collapses a single member union type back to a scalar type: out of scope, stage 2, structured output
- rewrites oneOf into the supported anyOf form: out of scope, stage 2, structured output
- appends constraint notes to an existing description: out of scope, stage 2, structured output
- terminates an existing description before appending notes: out of scope, stage 2, structured output
- leaves supported keywords untouched: out of scope, stage 2, structured output
- recurses into nested properties and array items: out of scope, stage 2, structured output
- recurses into every combinator branch: out of scope, stage 2, structured output
- recurses into reusable definitions: out of scope, stage 2, structured output
- recurses into tuple form items: out of scope, stage 2, structured output
- sanitizes the schema from the issue reproduction: out of scope, stage 2, structured output
- sanitizes a nullable property built by the Illuminate JsonSchema builder: out of scope, stage 2, structured output

## `tests/Unit/Gateway/Concerns/HandlesFailoverErrorsTest.php`

- 401 hints at a missing or invalid API key: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- overriding overloadedStatusCodes replaces the default 503: unnecessary, it guards a PHP extension point; each Rust driver maps its own statuses
- 429 takes precedence over insufficient credit pattern matching: covered, `tests/anthropic_responses.rs` `credit_errors_and_rate_limits_are_told_apart`
- 429 with an OpenAI billing error throws InsufficientCreditsException: covered, `tests/anthropic_responses.rs` `credit_errors_and_rate_limits_are_told_apart`
- 429 with an OpenAI slow_down error still throws RateLimitedException: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- billing error codes are only mapped on a 429 response: covered, `tests/anthropic_responses.rs` `credit_errors_and_rate_limits_are_told_apart`
- billing error codes are ignored when insufficientCreditCodes is overridden empty: unnecessary, it guards a PHP extension point; each Rust driver maps its own codes
- 429 with a non-JSON body still throws RateLimitedException: covered, `tests/anthropic_responses.rs` `credit_errors_and_rate_limits_are_told_apart`
- 429 with an insufficient_quota error is not retried: covered, `tests/anthropic_responses.rs` `credit_errors_and_rate_limits_are_told_apart`
- 402 throws InsufficientCreditsException without requiring patterns: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- non-matching message is rethrown as the original RequestException: covered, `tests/anthropic_responses.rs` `http_errors_become_typed_errors`
- non-string message is rethrown as the original RequestException: covered, `tests/anthropic_responses.rs` `credit_errors_and_rate_limits_are_told_apart`
- a rate limited or overloaded request is retried once after its Retry-After delay: covered, `tests/anthropic_responses.rs` `a_short_retry_after_is_waited_for_once_before_failing`
- a request that is still rate limited after the retry fails over: covered, `tests/anthropic_responses.rs` `a_short_retry_after_is_waited_for_once_before_failing`
- a request is not retried without a short Retry-After on a failoverable status: covered, `tests/anthropic_responses.rs` `a_long_retry_after_fails_at_once`

## `tests/Unit/Gateway/Concerns/ResolvesToolNameTest.php`

- resolveToolName falls back to class basename when tool has no name() method: unnecessary, `#[tool]` names a tool after its function
- resolveToolName prefers the declared name() method when present: covered, `tests/anthropic_requests.rs` `tools_are_sent_with_their_description_and_input_schema`
- resolveToolName falls back when name() is not callable: unnecessary, `Tool::name` is a required trait method
- findTool matches a tool by its declared name() when multiple share a class: unnecessary, each `#[tool]` function is a type of its own
- findTool returns null when no tool matches: covered, `tests/tools.rs` `calling_a_tool_the_agent_lacks_fails_the_run`

## `tests/Unit/Responses/Data/FinishReasonTest.php`

- finish reason enum has expected cases: covered, `src/response.rs` `finish_reasons_serialize_in_snake_case`

## `tests/Unit/Responses/Data/MetaTest.php`

- meta extracts provider and model from response: unnecessary, there is no separate meta object: provider, model and citations are fields of `AgentResponse` and `Step`
- meta accepts null provider and model: unnecessary, there is no separate meta object: provider, model and citations are fields of `AgentResponse` and `Step`
- meta returns empty citations when not provided: unnecessary, there is no separate meta object: provider, model and citations are fields of `AgentResponse` and `Step`
- meta to array includes provider model and citations: unnecessary, there is no separate meta object: provider, model and citations are fields of `AgentResponse` and `Step`
- meta json serialize returns to array: unnecessary, there is no separate meta object: provider, model and citations are fields of `AgentResponse` and `Step`

## `tests/Unit/Responses/Data/StepTest.php`

- step to array returns all properties including serialized usage and meta: out of scope, stage 2, queueing
- step json serialize returns to array: out of scope, stage 2, queueing

## `tests/Unit/Responses/Data/TextUsageTest.php`

- usage defaults to zero tokens and unreported details: covered, `src/usage.rs` `usage_serializes_every_count_and_reads_it_back`
- usage derives totals from the inclusive input and output counts: covered, `src/usage.rs` `adding_keeps_a_detail_unreported_only_when_neither_side_reported_it`
- usage treats unreported cache counts as zero when deriving the uncached input: covered, `src/usage.rs` `uncached_input_leaves_out_both_cache_buckets`
- usage add sums every count: covered, `src/usage.rs` `adding_keeps_a_detail_unreported_only_when_neither_side_reported_it`
- usage add keeps a detail null only when neither side reported it: covered, `src/usage.rs` `adding_keeps_a_detail_unreported_only_when_neither_side_reported_it`
- usage from array restores what to array serialized: covered, `src/usage.rs` `usage_serializes_every_count_and_reads_it_back`
- usage to array serializes every count: covered, `src/usage.rs` `usage_serializes_every_count_and_reads_it_back`

## `tests/Unit/Responses/Data/ToolCallTest.php`

- tool call stores all properties: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- tool call to array returns all properties: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- tool call json serialize returns to array: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion

## `tests/Unit/Responses/Data/ToolResultTest.php`

- tool result stores all properties: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- tool result to array returns all properties: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- tool result json serialize returns to array: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- tool result to array includes the denied key only when denied: out of scope, stage 2, tool approvals
- tool result from array hydrates the denied flag from its key: out of scope, stage 2, tool approvals
- tool result to array includes the failed key only when failed: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- tool result from array hydrates the failed flag from its key: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- tool result reports its error only when the call did not succeed: covered, `tests/tools.rs` `a_failing_tool_tells_the_model_and_the_run_continues`
- tool result text serializes array results without escaping slashes or unicode: covered, `tests/tools.rs` `a_tool_may_return_text_or_json_and_any_error`
- tool result text passes through strings and casts everything else: covered, `tests/tools.rs` `a_tool_may_return_text_or_json_and_any_error`

## `tests/Unit/Responses/Data/UrlCitationTest.php`

- url citation stores url and title: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- url citation stores span indices when provided: out of scope, stage 4, other providers
- url citation to array returns all fields: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion
- url citation json serialize returns to array: unnecessary, a plain struct that derives `Serialize` and `Deserialize`; serde does the conversion

## `tests/Unit/Responses/StreamableAgentResponseTest.php`

- top level text and usage ignore the output a still running tool reported: out of scope, stage 2, sub-agents
- streamed response tool aggregates count a tool call once, not its preliminary output: out of scope, stage 2, sub-agents
- a failure is reported to the catch callbacks once, however often the stream is re-iterated: unnecessary, an `AgentStream` is a `Stream`, read once

## `tests/Unit/Responses/StreamedAgentResponseTest.php`

- a paused stream exposes the steps carried by the approval request: out of scope, stage 2, tool approvals
- a completed stream exposes the steps carried by the stream end: covered, `tests/events.rs` `a_stream_dispatches_its_events_once_it_ends`
- a stream carrying neither event exposes no steps: unnecessary, a run that ends without its `StreamEnd` ends with an error, so no response exists

## `tests/Unit/Streaming/CitationTest.php`

- combine collects the sources a run cited: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine keeps every mention, the way a generated response does: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine ignores events that are not citations: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine returns nothing when the run cited nothing: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events

## `tests/Unit/Streaming/ProviderToolEventTest.php`

- a provider tool event includes the invocation it belongs to: unnecessary, stream events carry no IDs of their own; the stream and every agent event carry the run's `invocation_id`

## `tests/Unit/Streaming/ReasoningDeltaTest.php`

- combine joins deltas of a single reasoning block without separators: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine separates reasoning from different steps with a blank line: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine drops whitespace-only reasoning blocks: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine ignores events that are not reasoning deltas: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine returns an empty string when there are no reasoning deltas: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events

## `tests/Unit/Streaming/TextDeltaTest.php`

- combine joins the deltas of a single step without separators: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine separates the text of different steps with a blank line: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine keeps a step whole when a provider splits it around a citation: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine drops a step that produced only whitespace: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine continues a step that ran no tools without a separator: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine ignores events that are not text deltas: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine joins deltas that arrive before any step start: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events
- combine returns an empty string when there are no text deltas: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events

## `tests/Unit/Streaming/ToolApprovalRequestTest.php`

- the replay state never reaches a serialized event: out of scope, stage 2, tool approvals

## `tests/Unit/Streaming/ToolResultTest.php`

- a preliminary result flags itself while keeping the identity of the tool call it belongs to: out of scope, stage 2, sub-agents
- a settled result says nothing about being preliminary: out of scope, stage 2, sub-agents

## `tests/Unit/ToolChoiceTest.php`

- constructor and tool() build the expected mode and tool name: out of scope, stage 2, tool choice, which comes with structured output
- tool mode requires a non-empty tool name: out of scope, stage 2, tool choice, which comes with structured output
- non-tool modes reject a tool name: out of scope, stage 2, tool choice, which comes with structured output
- from coerces instances and strings: out of scope, stage 2, tool choice, which comes with structured output
- from accepts array shorthand for tool selection: out of scope, stage 2, tool choice, which comes with structured output
- from rejects invalid values: out of scope, stage 2, tool choice, which comes with structured output
- options resolve tool choice from the attribute: out of scope, stage 2, tool choice, which comes with structured output
- options resolve tool choice from the method over the attribute: out of scope, stage 2, tool choice, which comes with structured output
- options coerce a plain string from the method: out of scope, stage 2, tool choice, which comes with structured output
- options leave tool choice null when the agent declares none: out of scope, stage 2, tool choice, which comes with structured output
- forStep releases a forced tool choice after the first step: out of scope, stage 2, tool choice, which comes with structured output
- forStep keeps auto and none tool choices on every step: out of scope, stage 2, tool choice, which comes with structured output
- forStep preserves other options when releasing the tool choice: out of scope, stage 2, tool choice, which comes with structured output
- forStep is a no-op when no tool choice is set: out of scope, stage 2, tool choice, which comes with structured output

## `tests/Unit/Attributes/StrictTest.php`

- isAppliedTo returns true when target has the attribute: out of scope, stage 2, structured output
- isAppliedTo returns false when target does not have the attribute: out of scope, stage 2, structured output
- isAppliedTo returns false when target is null: out of scope, stage 2, structured output

## `tests/Unit/Concerns/JoinsReasoningTest.php`

- it separates each block with a blank line: covered, `src/response.rs` `reasoning_blocks_are_separated_by_a_blank_line_and_empty_ones_dropped`
- it drops blocks that hold no text: covered, `src/response.rs` `reasoning_blocks_are_separated_by_a_blank_line_and_empty_ones_dropped`
- it joins a collection the same way it joins an array: unnecessary, `join_reasoning` takes any iterator
- combining reasoning deltas applies the same rule: unnecessary, a streamed run builds its response from its steps, as a prompted run does, instead of recombining stream events

## `tests/Integration/AgentFakeIsolationTest.php`

- faking one agent doesnt affect another agent: covered, `tests/fakes.rs` `faking_one_agent_leaves_the_others_alone`

## `tests/Integration/AgentTest.php`

- agents can get a simple text response: covered, `tests/live.rs` `a_live_prompt_answers`
- agents can load a skill from a catalog longer than 1024 characters: out of scope, stage 2, skills
- ad hoc agents can be prompted: out of scope, stage 2, anonymous agents
- agents can stream a response: covered, `tests/live.rs` `a_live_stream_streams_text_and_ends`
- agents stream tool input as it arrives: covered, `tests/anthropic_streaming.rs` `a_streamed_tool_call_streams_its_input_runs_the_tool_and_continues`
- agents can queue a response: out of scope, stage 2, queueing
- ad hoc agents can queue a response: out of scope, stage 2, queueing
- ad hoc structured agents can queue a response: out of scope, stage 2, queueing
- agents can have conversation state: covered, `tests/agents.rs` `the_conversation_is_sent_ahead_of_the_prompt`
- agents can have structured output: out of scope, stage 2, structured output
- ad hoc agents can have structured output: out of scope, stage 2, structured output
- agents can use tools: covered, `tests/live.rs` `a_live_prompt_calls_a_tool`
- agent middleware can steer each generation step: out of scope, stage 2, agent middleware
- agents can replay empty tool arguments: covered, `tests/agents.rs` `a_conversation_with_tool_calls_is_rebuilt_for_the_provider`
- agents can analyze text document attachments: out of scope, stage 2, attachments
- agents can analyze local image attachments with a detected mime type: out of scope, stage 2, attachments
- a throwing tool returns its failure to the model: covered, `tests/tools.rs` `a_failing_tool_tells_the_model_and_the_run_continues`
- openai replays echoed output blocks on a store=false tool-call continuation: out of scope, stage 4, other providers
- openai-compatible streams parallel tool calls sent without an index and finished with stop: out of scope, stage 4, other providers
- openai-compatible prompts with a tool call finished with stop: out of scope, stage 4, other providers
- agents surface the reasoning a prompted turn produced: covered, `tests/anthropic_responses.rs` `thinking_blocks_become_the_reasoning_and_redacted_thinking_adds_none`
- agents surface the same reasoning whether prompted or streamed: covered, `tests/anthropic_streaming.rs` `a_thinking_block_streams_as_reasoning_outside_the_message`
