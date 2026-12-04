# Introduction

Laravel AI for Rust is made of two packages for [Laravel for Rust](https://laravel.com/rust/docs):

- **`laravel-ai-rust`** brings agents, tools, MCP, structured output and streaming, following the [Laravel AI SDK](https://laravel.com/php/docs/ai-sdk).
- **`laravel-converse-rust`** brings chat bots and a web chat answered by those agents, following [Laravel Converse](https://laravel.com/php/docs/converse).

The features match the PHP packages, while the APIs are designed for Rust and follow the conventions of Laravel for Rust: typed tools and agents, capabilities as traits, runs as streams of typed events, and a Cargo feature for each provider and platform.

This is a community port, not affiliated with or endorsed by Laravel.

## Status

The packages are under construction and not yet published on crates.io. The [roadmap](https://github.com/leonhausdorf/laravel-ai-rust/blob/main/UPSTREAM.md) lists the stages and the upstream releases they follow. Each page of this documentation describes what is built; nothing here describes plans.
