# Laravel AI and Converse for Laravel for Rust

Two packages for [Laravel for Rust](https://laravel.com/rust/docs):

- **`laravel-ai-rust`** brings agents, tools, MCP, structured output and streaming, following the [Laravel AI SDK](https://laravel.com/php/docs/ai-sdk).
- **`laravel-converse-rust`** brings chat bots and a web chat answered by those agents, following [Laravel Converse](https://laravel.com/php/docs/converse). Its web chat speaks AG-UI, so the official `@laravel/converse-vue` and `@laravel/converse-react` components work unchanged.

This is a community port, not affiliated with or endorsed by Laravel. It is not a line-by-line translation: the features match the PHP packages, while the APIs are designed for Rust and follow the conventions of Laravel for Rust.

## Status

Work in progress, nothing is published on crates.io yet. The stages are tracked in [UPSTREAM.md](UPSTREAM.md).

## License

MIT, see [LICENSE.md](LICENSE.md). Both packages are derived from `laravel/ai` and `laravel/converse`, copyright Taylor Otwell, MIT.
