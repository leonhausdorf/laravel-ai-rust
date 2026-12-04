//! The attributes of `laravel-ai-rust`. Use them through `laravel_ai`, which re-exports them.

mod agent;
mod tool;

use proc_macro::TokenStream;

/// Declares a struct as an agent and sets its defaults, such as
/// `#[agent(model = "claude-sonnet-5-5", max_steps = 8, temperature = 0.2, cache_instructions)]`.
#[proc_macro_attribute]
pub fn agent(arguments: TokenStream, item: TokenStream) -> TokenStream {
    agent::expand(arguments.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Turns an async function into a tool the model may call. Its doc comment is the description
/// the model reads, and its first argument is the input the model writes.
#[proc_macro_attribute]
pub fn tool(arguments: TokenStream, item: TokenStream) -> TokenStream {
    tool::expand(arguments.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
