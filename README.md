# Ariadne

An OpenAI-compatible intelligent router for locally-running [llama.cpp](https://github.com/ggerganov/llama.cpp) backends.

Ariadne acts as a transparent proxy that receives chat completion requests and forwards them to the appropriate local model based on two mechanisms, in priority order:

1. **Explicit model alias** — the client specifies a known model name in the request
2. **Content-based routing** — Ariadne inspects the message text and matches it against configurable regex patterns, selecting the best backend automatically

Responses are forwarded byte-for-byte from the backend, including streaming (SSE). Any client that speaks the OpenAI API (Claude Code, continue.dev, Open WebUI, etc.) works without modification.

## Prerequisites

- [Rust](https://rustup.rs/) (stable, 1.75+)
- One or more running llama.cpp server instances (e.g. `llama-server`)

## Build

```bash
cargo build --release
```

The binary is placed at `target/release/ariadne`.

## Run

```bash
cargo run --release
```

Or after building:

```bash
./target/release/ariadne
```

Ariadne reads `config.toml` from the current working directory on startup and immediately begins listening on the configured port. Invalid configuration causes a startup panic (fail-fast).

## Configuration

All configuration lives in `config.toml` at the project root.

### Full example

```toml
[server]
port = 3000
default_model = "qwen-14b"

[[models]]
alias = "qwen-4b"
url = "http://localhost:8081"

[[models]]
alias = "qwen-14b"
url = "http://localhost:8082"

[[models]]
alias = "qwen-32b"
url = "http://localhost:8083"

[routing]
enabled = true

[[routing.rules]]
pattern = "\\b(function_call|tool_call|tool_use|use_tool|<tool_call)\\b"
model = "qwen-14b"
priority = 1

[[routing.rules]]
pattern = "\\b(reason through|think step.by.step|explain why|analyze|diagnose|architect)\\b"
model = "qwen-32b"
priority = 2

[[routing.rules]]
pattern = "\\b(complete|autocomplete|fill in|tab complete)\\b"
model = "qwen-4b"
priority = 3
```

### `[server]`

| Key | Type | Description |
|-----|------|-------------|
| `port` | integer | TCP port Ariadne listens on |
| `default_model` | string | Alias to use when no explicit model is provided and no routing rule matches |

### `[[models]]`

Defines the set of known backends. Each entry has:

| Key | Type | Description |
|-----|------|-------------|
| `alias` | string | Name clients use when specifying a model (e.g. `"qwen-14b"`) |
| `url` | string | Base URL of the llama.cpp backend (e.g. `"http://localhost:8082"`) |

Requests are forwarded to `{url}/v1/chat/completions`.

### `[routing]`

| Key | Type | Description |
|-----|------|-------------|
| `enabled` | bool | Set to `false` to disable content-based routing entirely; all requests fall back to `default_model` unless an explicit alias is used |

### `[[routing.rules]]`

Each rule is a pattern that is tested against the concatenated text of all messages in the request.

| Key | Type | Description |
|-----|------|-------------|
| `pattern` | string | Case-insensitive regex matched against message content |
| `model` | string | Alias of the backend to route to on a match |
| `priority` | integer | Evaluation order — lower numbers are checked first; the first match wins |

## Routing logic

For each incoming request Ariadne applies the following priority chain:

1. If the request's `model` field matches a known alias, forward to that backend immediately.
2. If content routing is enabled, concatenate all message text and test rules in ascending priority order. Forward to the first matching rule's backend.
3. Forward to `default_model`.

Unknown aliases do not produce an error — they fall through to the default.

## API

Ariadne exposes a single endpoint:

```
POST /v1/chat/completions
```

The request and response shapes are identical to the [OpenAI Chat Completions API](https://platform.openai.com/docs/api-reference/chat). Both streaming (`"stream": true`) and non-streaming responses are supported.

**Error responses:**

| Status | Cause |
|--------|-------|
| 400 | Request body is not valid JSON |
| 502 | Backend is unreachable |

## Logging

Ariadne uses structured logging via `tracing`. Set the `RUST_LOG` environment variable to control verbosity:

```bash
RUST_LOG=debug cargo run --release   # detailed routing decisions
RUST_LOG=info  cargo run --release   # startup and per-request summaries (default)
RUST_LOG=warn  cargo run --release   # errors only
```

Key log events:

- `INFO  ariadne` — `Ariadne listening on 0.0.0.0:{port}`
- `INFO  ariadne` — `routing request` — model alias selected, backend URL, stream flag
- `DEBUG ariadne` — `content rule matched` — which pattern triggered and which model was chosen
- `ERROR ariadne` — `Backend unreachable` / `Failed to read backend response`

## Running tests

```bash
cargo test
```

The test suite covers explicit alias selection, content rule matching, priority ordering, and default fallback behaviour.
