# laravel-ai-rust

Two Laravel for Rust packages: `crates/laravel-ai-rust` (library `laravel_ai`) and `crates/laravel-converse-rust` (library `laravel_converse`). They port the features of `laravel/ai` and `laravel/converse` at the releases in `UPSTREAM.md`.

## Rules

- Not a line-by-line PHP port. Match the features, design the API for Rust the way Laravel for Rust designs its own: typed inputs and outputs, traits for capabilities, `Stream`s of closed enums for events, Cargo features for each provider and platform, a typed error enum per crate.
- Follow the installed Laravel for Rust docs (`docs/` inside the `laravel-rust` crate in the Cargo registry), above all `packages.md`. Never guess an API from Laravel PHP.
- Use the framework instead of building your own: HTTP client and its fakes, queues, events, broadcasting, workflows, cache locks, filesystem, testing with `#[laravel::test]`.
- Depend on `laravel-rust` with default features off and enable only what a crate uses.
- The upstream tests are the checklist of behaviour, not a template for names or APIs.
- Comments only for a non-obvious why.

## Commands

- `cargo build --workspace`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt --all`
