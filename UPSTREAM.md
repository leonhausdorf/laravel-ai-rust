# Upstream

The port follows these releases. Later upstream changes are brought over on purpose, one release at a time.

| Package | Release | Commit |
| --- | --- | --- |
| [laravel/ai](https://github.com/laravel/ai) | v1.5.0 | `aaf12499d0bccd626a52cd5f276532432321dd28` |
| [laravel/converse](https://github.com/laravel/converse) | v1.0.2 | `08a753561e17331b34f3f4cc0b8b78d1d9e41591` |

Built on [laravel-rust](https://crates.io/crates/laravel-rust) 0.2.

## Stages

| Stage | Package | Scope | State |
| --- | --- | --- | --- |
| 1 | laravel-ai-rust | Foundation: configuration, Anthropic, agents, prompting, context, tools, streaming (AG-UI, Vercel), usage, prompt caching, fakes, events | Built, not merged |
| 2 | laravel-ai-rust | Stored conversations, attachments, structured output and tool choice, anonymous agents, tool approvals, MCP tools, deferred tools, middleware, sub-agents, skills, failover, queueing, broadcasting | Planned |
| 3 | laravel-converse-rust | Core and web chat for `@laravel/converse-vue` | Planned |
| 4 | laravel-ai-rust | All other providers | Planned |
| 5 | laravel-ai-rust | Images, audio, transcription, embeddings, reranking, classification, files, vector stores, provider and filesystem tools | Planned |
| 6 | laravel-converse-rust | Slack, Telegram, GitHub, terminal, custom drivers, cards, accounts, schedules | Planned |

Each stage keeps a list of the upstream behaviour it covers: ported, made unnecessary by Rust (for example checks the compiler performs), or left out on purpose with a reason. Stage 1: [docs/coverage/stage-1.md](docs/coverage/stage-1.md).
