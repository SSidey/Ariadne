---
domain: router
slug: transparent-proxy
status: active
---

# Transparent Proxy

## Raw Requirement

Implement a correct OpenAI-compatible `/v1/chat/completions` endpoint that acts as a transparent proxy to locally-running llama.cpp servers. The router must read its configuration from `config.toml` at startup. Each model alias defined in the config maps to a backend URL. Incoming requests are forwarded verbatim to the backend resolved from the `model` field in the request body. Responses are returned to the client verbatim — no wrapping, no custom envelope. Both streaming (SSE) and non-streaming request paths must be handled correctly. If the requested model alias is not found in the config, the router falls back to the configured default model. If the backend is unreachable, the router returns an appropriate HTTP error to the client.

## Description

`src/config.rs` defines `Config`, `ServerConfig`, and `ModelConfig` structs which are deserialised from `config.toml` at startup using `serde` + `toml`. `src/proxy.rs` implements the `forward` async function which accepts the resolved backend URL and the raw request body bytes, builds an outbound `reqwest` request preserving all headers relevant to streaming, and pipes the response back to the Axum handler. The Axum handler in `src/main.rs` is wired to `POST /v1/chat/completions`: it reads the request body, extracts the `model` field, resolves the backend URL from the config, and delegates to `proxy::forward`. The `stream` field in the request body determines whether the response is returned as a streaming SSE body or as a buffered JSON response — in both cases the bytes originate from the backend and are not parsed or modified by Ariadne.

```mermaid
flowchart TD
    Client[Client\nclaude-code / continue.dev]
    Handler[POST /v1/chat/completions\nsrc/main.rs]
    Resolve[Resolve backend URL\nfrom config model aliases]
    Default[Fall back to\ndefault_model]
    Forward[proxy::forward\nsrc/proxy.rs]
    Backend3B[llama.cpp :8081\nqwen-4b]
    Backend14B[llama.cpp :8082\nqwen-14b]
    Backend32B[llama.cpp :8083\nqwen-32b]
    StreamResp[SSE passthrough\nContent-Type: text/event-stream]
    JSONResp[Buffered JSON response]

    Client -->|POST with model field| Handler
    Handler -->|model alias known| Resolve
    Handler -->|model alias unknown| Default
    Resolve --> Forward
    Default --> Forward
    Forward -->|alias routes| Backend3B
    Forward -->|alias routes| Backend14B
    Forward -->|alias routes| Backend32B
    Backend3B -->|stream:true| StreamResp
    Backend3B -->|stream:false| JSONResp
    StreamResp --> Client
    JSONResp --> Client
```

## Backlinks

### Parents

| Label | Path | Purpose |
|-------|------|---------|
| Harness README | .moeb/README.md | Root index and policy document |
| Project Scaffold | specifications/router/router.project-scaffold.md | Establishes the module layout and dependency tree this specification builds upon |

### External

*(none)*

## Steps

### Step 1 — Write `config.toml` at the project root

Create `config.toml` with the following content. This file is the runtime configuration and is not a harness artifact:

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
```

### Step 2 — Implement `src/config.rs`

Replace the stub with the following structs and loader function:

```rust
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone)]
pub struct Config {
    pub server: ServerConfig,
    pub models: Vec<ModelConfig>,
}

#[derive(Deserialize, Clone)]
pub struct ServerConfig {
    pub port: u16,
    pub default_model: String,
}

#[derive(Deserialize, Clone)]
pub struct ModelConfig {
    pub alias: String,
    pub url: String,
}

impl Config {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&text)?;
        Ok(config)
    }

    /// Returns a map of alias → URL for fast lookup.
    pub fn alias_map(&self) -> HashMap<String, String> {
        self.models
            .iter()
            .map(|m| (m.alias.clone(), m.url.clone()))
            .collect()
    }

    /// Resolves an alias to a backend URL, falling back to default_model if unknown.
    pub fn resolve(&self, alias: &str, map: &HashMap<String, String>) -> Option<String> {
        map.get(alias)
            .or_else(|| map.get(&self.server.default_model))
            .cloned()
    }
}
```

Add `anyhow = "1"` to `[dependencies]` in `Cargo.toml`.

### Step 3 — Implement `src/proxy.rs`

Replace the stub with the forward function. This function receives the resolved backend URL, the raw request body bytes, and whether the client requested streaming. It forwards the request to the backend and returns an Axum `Response`:

```rust
use axum::body::Body;
use axum::http::{Response, StatusCode};
use bytes::Bytes;
use reqwest::Client;

pub async fn forward(
    client: &Client,
    backend_url: &str,
    body_bytes: Bytes,
    is_stream: bool,
) -> Response<Body> {
    let result = client
        .post(backend_url)
        .header("Content-Type", "application/json")
        .body(body_bytes)
        .send()
        .await;

    match result {
        Err(e) => {
            tracing::error!("Backend unreachable: {e}");
            Response::builder()
                .status(StatusCode::BAD_GATEWAY)
                .body(Body::from(format!("{{\"error\":\"backend unavailable: {e}\"}}")))
                .unwrap()
        }
        Ok(resp) => {
            let status = resp.status();
            if is_stream {
                let stream = resp.bytes_stream();
                Response::builder()
                    .status(status)
                    .header("Content-Type", "text/event-stream; charset=utf-8")
                    .header("Cache-Control", "no-cache")
                    .header("X-Accel-Buffering", "no")
                    .body(Body::from_stream(stream))
                    .unwrap()
            } else {
                match resp.bytes().await {
                    Ok(bytes) => Response::builder()
                        .status(status)
                        .header("Content-Type", "application/json")
                        .body(Body::from(bytes))
                        .unwrap(),
                    Err(e) => {
                        tracing::error!("Failed to read backend response: {e}");
                        Response::builder()
                            .status(StatusCode::BAD_GATEWAY)
                            .body(Body::from(format!("{{\"error\":\"backend read failed: {e}\"}}")))
                            .unwrap()
                    }
                }
            }
        }
    }
}
```

Add `bytes = "1"` to `[dependencies]` in `Cargo.toml`.

### Step 4 — Implement the Axum handler and server in `src/main.rs`

Replace the minimal stub with the full entry point:

```rust
mod config;
mod proxy;
mod routing;

use axum::{
    body::Bytes,
    extract::State,
    http::StatusCode,
    response::Response,
    routing::post,
    Router,
};
use reqwest::Client;
use std::{collections::HashMap, sync::Arc};
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    client: Client,
    config: Arc<config::Config>,
    alias_map: Arc<HashMap<String, String>>,
}

async fn chat_completions(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Response, StatusCode> {
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;

    let requested_model = json
        .get("model")
        .and_then(|v| v.as_str())
        .unwrap_or(&state.config.server.default_model);

    let is_stream = json.get("stream").and_then(|v| v.as_bool()).unwrap_or(false);

    let backend_url = state
        .config
        .resolve(requested_model, &state.alias_map)
        .ok_or(StatusCode::BAD_GATEWAY)?;

    tracing::info!(model = requested_model, backend = %backend_url, stream = is_stream, "routing request");

    Ok(proxy::forward(&state.client, &backend_url, body, is_stream).await)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("ariadne=info".parse().unwrap()))
        .init();

    let cfg = config::Config::load("config.toml").expect("failed to load config.toml");
    let alias_map = cfg.alias_map();
    let port = cfg.server.port;

    let state = AppState {
        client: Client::new(),
        config: Arc::new(cfg),
        alias_map: Arc::new(alias_map),
    };

    let app = Router::new()
        .route("/v1/chat/completions", post(chat_completions))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .expect("failed to bind");

    tracing::info!("Ariadne listening on 0.0.0.0:{port}");
    axum::serve(listener, app).await.expect("server error");
}
```

### Step 5 — Run `cargo build --release`

Run `cargo build --release` via `run_command`. Resolve any compilation errors before proceeding. Zero errors is required; warnings are acceptable.

### Step 6 — Write and run a smoke test

Add an integration test in `src/main.rs` under `#[cfg(test)]` that:
1. Constructs an `AppState` with a mock config pointing to an intentionally unreachable URL (`http://127.0.0.1:1`).
2. Calls `chat_completions` directly with a minimal JSON body `{"model":"qwen-4b","messages":[]}`.
3. Asserts the response status is `502 Bad Gateway` (unreachable backend).

Run `cargo test` and confirm the test passes.

## Decisions

### Decision 1 — Verbatim response passthrough; no custom envelope

**Rationale:** The existing Ariadne code wraps every backend response in a custom JSON object (`model_selected`, `routed_to`, `task_type`, `response`). This makes the router incompatible with every OpenAI-compatible client including Claude Code and continue.dev, which expect the standard response format. The transparent proxy approach means Ariadne is invisible to well-behaved clients.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Custom envelope with routing metadata | Breaks all OpenAI-compatible clients; any client that wants routing metadata can read the `X-Ariadne-*` response headers instead (a future extension) |
| Modify the `model` field in the forwarded request to match the backend's internal model name | The backend (llama.cpp) ignores the `model` field entirely; modifying it adds complexity with no benefit |

**Consequences:** The response the client receives is byte-for-byte identical to the backend response. Ariadne has no visibility into the response content; it cannot inject metadata into the response body.

### Decision 2 — `stream` field in request body governs response path selection

**Rationale:** The OpenAI API contract defines `"stream": true` in the request body as the signal that the client expects SSE. Reading this field is the correct, spec-compliant way to branch between the two response paths. Inspecting `Accept` headers or response `Content-Type` from the backend would be fragile.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Always use streaming passthrough regardless of `stream` field | Non-streaming clients would receive an SSE byte stream they cannot parse |
| Inspect the backend response `Content-Type` to decide | Requires buffering the response start to read headers before deciding; adds latency and complexity |

**Consequences:** If a client sends `"stream": true`, Ariadne unconditionally uses the SSE passthrough path. The backend is expected to honour the `stream` field it receives (llama.cpp does).

### Decision 3 — Unknown model alias falls back to `default_model`; no hard 404

**Rationale:** Claude Code and continue.dev send whatever model string they are configured with. If a user misconfigures the model name, a hard 404 produces an opaque error. The fallback gives a working response from the best available model while the user diagnoses their configuration.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Return 404 for unknown aliases | Correct in principle but harsh; breaks the client without a clear error message |
| Return 404 with a JSON body listing known aliases | Better UX but the `content-routing` spec already handles the case where no explicit alias is provided; a hard 404 only triggers when the alias is actively wrong |

**Consequences:** A misconfigured alias silently routes to the default model. A future specification may add a strict mode that rejects unknown aliases.

### Decision 4 — Config is loaded once at startup and held in `Arc<Config>`

**Rationale:** `config.toml` is a static file. Loading it on every request would add unnecessary filesystem I/O. An `Arc<Config>` shared across Axum handler tasks is the standard Rust pattern for shared immutable state in async servers.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Reload config on every request | Unnecessary filesystem I/O; adds latency |
| Hot-reload config on file change (inotify/FSEvents) | Significant complexity; out of scope for this specification |

**Consequences:** Changing `config.toml` requires restarting Ariadne.

## Rubric

### Structured

| Name | Description | Threshold | Pass Condition |
|------|-------------|-----------|----------------|
| `cargo-build-clean` | `cargo build --release` completes with zero errors | Zero errors | `cargo build --release` exits 0 |
| `cargo-test-pass` | All tests pass with zero failures | Zero failures | `cargo test` exits 0 |
| `response-passthrough` | The response body is not modified or wrapped by Ariadne | Zero wrapper fields (`model_selected`, `routed_to`, `task_type`) in any response | Code review: `proxy::forward` does not deserialise the response body; it returns bytes from the backend directly |
| `streaming-path-correct` | When `stream: true`, the response uses `Content-Type: text/event-stream` and streams bytes from the backend without buffering | Verified by code review | `proxy::forward` branches on `is_stream`; the `true` branch calls `bytes_stream()` and never calls `.bytes().await` |
| `no-drift` | This specification does not contradict any decision recorded in `router.project-scaffold.md` | Zero contradictions | Manual review of the scaffold's decisions |
| `spec-schema-compliance` | All required frontmatter fields and body sections are present and correctly ordered | 100% | Review against `.moeb/spec-schema.yaml` |

### Qualitative

- `proxy::forward` must not deserialise the response body for any purpose; it receives bytes from the backend and hands them to Axum unchanged.
- The Axum handler must log the resolved model alias, the target backend URL, and the `stream` flag at `INFO` level for every request, so that routing decisions are visible in the terminal without further tooling.
- `config::Config::resolve` must be a pure function with no side effects; it must not log, panic, or touch the filesystem.
- `config.toml` must include all three model aliases matching the user's running llama.cpp servers on ports 8081, 8082, and 8083.
