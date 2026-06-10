---
domain: router
slug: content-routing
status: active
---

# Content Routing

## Raw Requirement

Add a content-aware model-selection layer to the transparent proxy so that clients do not need to specify a model alias. When the `model` field in an incoming request matches a known alias, that alias is used as before. When the field is absent, empty, or not a known alias, Ariadne analyses the message content and selects the most appropriate model based on configurable routing rules declared in `config.toml`. The priority chain is: explicit alias → content analysis → configured default. Routing rules are regex patterns matched against the concatenated text of all messages in the request; each rule names a model alias and an integer priority (lower number = higher priority). The first matching rule in priority order wins.

## Description

`src/routing/mod.rs` is populated with a `Router` struct that holds the compiled routing rules and a reference to the alias map. Its `select` method takes the request's explicit model string (which may be absent or unrecognised) and the request's messages array and returns a resolved backend URL. The priority chain — explicit alias, then rules in ascending priority order, then default — is evaluated entirely inside `Router::select`. The Axum handler in `src/main.rs` is updated to instantiate a `Router` from the config at startup and call `Router::select` before delegating to `proxy::forward`. The `[routing]` section is added to `config.toml` with a `rules` array; each rule has a `pattern` (TOML string, treated as a case-insensitive regex), a `model` (alias name), and a `priority` (integer). The `regex` crate is added to `Cargo.toml`.

```mermaid
flowchart TD
    Request[Incoming request\nmodel field + messages]
    AliasKnown{model field is\na known alias?}
    UseAlias[Use explicit alias]
    Analyse[Concatenate all message content\napply rules in priority order]
    RuleMatch{Any rule matches?}
    UseRule[Use rule's model alias]
    UseDefault[Use config default_model]
    Resolve[Resolve alias → backend URL]
    Forward[proxy::forward]

    Request --> AliasKnown
    AliasKnown -- Yes --> UseAlias
    AliasKnown -- No --> Analyse
    Analyse --> RuleMatch
    RuleMatch -- Yes --> UseRule
    RuleMatch -- No --> UseDefault
    UseAlias --> Resolve
    UseRule --> Resolve
    UseDefault --> Resolve
    Resolve --> Forward
```

## Backlinks

### Parents

| Label | Path | Purpose |
|-------|------|---------|
| Harness README | .moeb/README.md | Root index and policy document |
| Project Scaffold | specifications/router/router.project-scaffold.md | Establishes the module layout; routing/mod.rs is the stub this spec populates |
| Transparent Proxy | specifications/router/router.transparent-proxy.md | Defines Config, alias_map, AppState, and proxy::forward that this spec extends |

### External

*(none)*

## Steps

### Step 1 — Add `regex` to `Cargo.toml`

Append the following dependency to the `[dependencies]` section of `Cargo.toml`:

```toml
regex = "1"
```

### Step 2 — Extend `config.toml` with routing rules

Append the `[routing]` section to `config.toml`. The rules below encode the three-tier logic discussed in the design: tool/function-call signals route to the 14B coder, explicit reasoning requests route to the 32B, and everything else falls through to the default (14B):

```toml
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

### Step 3 — Extend `src/config.rs` with routing config types

Add the following structs to `src/config.rs` and extend the `Config` struct with an optional `routing` field:

```rust
#[derive(Deserialize, Clone, Default)]
pub struct RoutingConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub rules: Vec<RoutingRule>,
}

#[derive(Deserialize, Clone)]
pub struct RoutingRule {
    pub pattern: String,
    pub model: String,
    pub priority: u32,
}
```

Update the `Config` struct to include:

```rust
#[serde(default)]
pub routing: RoutingConfig,
```

### Step 4 — Implement `src/routing/mod.rs`

Replace the stub with the `Router` struct and its `select` method:

```rust
use regex::{Regex, RegexBuilder};
use crate::config::{Config, RoutingRule};
use std::collections::HashMap;

pub struct Router {
    rules: Vec<CompiledRule>,
    enabled: bool,
}

struct CompiledRule {
    regex: Regex,
    model: String,
    priority: u32,
}

impl Router {
    pub fn new(config: &Config) -> Self {
        let mut rules: Vec<CompiledRule> = config
            .routing
            .rules
            .iter()
            .filter_map(|r| {
                RegexBuilder::new(&r.pattern)
                    .case_insensitive(true)
                    .build()
                    .ok()
                    .map(|regex| CompiledRule {
                        regex,
                        model: r.model.clone(),
                        priority: r.priority,
                    })
            })
            .collect();

        // Sort ascending by priority so lower numbers are checked first.
        rules.sort_by_key(|r| r.priority);

        Router {
            rules,
            enabled: config.routing.enabled,
        }
    }

    /// Selects a backend URL given the explicit model string from the request and
    /// the messages array. Returns the resolved URL or None if no backend is found.
    pub fn select(
        &self,
        explicit_model: Option<&str>,
        messages: &[serde_json::Value],
        alias_map: &HashMap<String, String>,
        default_model: &str,
    ) -> Option<String> {
        // 1. Explicit alias takes priority.
        if let Some(alias) = explicit_model {
            if let Some(url) = alias_map.get(alias) {
                return Some(url.clone());
            }
        }

        // 2. Content analysis (only when routing is enabled).
        if self.enabled && !self.rules.is_empty() {
            let text = extract_text(messages);
            for rule in &self.rules {
                if rule.regex.is_match(&text) {
                    tracing::debug!(pattern = %rule.regex, model = %rule.model, "content rule matched");
                    if let Some(url) = alias_map.get(&rule.model) {
                        return Some(url.clone());
                    }
                }
            }
        }

        // 3. Default fallback.
        alias_map.get(default_model).cloned()
    }
}

fn extract_text(messages: &[serde_json::Value]) -> String {
    messages
        .iter()
        .filter_map(|m| m.get("content").and_then(|c| c.as_str()))
        .collect::<Vec<_>>()
        .join("\n")
}
```

### Step 5 — Update `src/main.rs` to use `Router`

Add a `router` field to `AppState`:

```rust
#[derive(Clone)]
struct AppState {
    client: Client,
    config: Arc<config::Config>,
    alias_map: Arc<HashMap<String, String>>,
    router: Arc<routing::Router>,
}
```

In the `chat_completions` handler, replace the direct `config.resolve` call with a call to `router.select`:

```rust
let requested_model = json.get("model").and_then(|v| v.as_str());

let backend_url = state
    .router
    .select(
        requested_model,
        json.get("messages").and_then(|v| v.as_array()).map(|a| a.as_slice()).unwrap_or(&[]),
        &state.alias_map,
        &state.config.server.default_model,
    )
    .ok_or(StatusCode::BAD_GATEWAY)?;
```

In `main`, construct the `Router` after loading the config and include it in the state:

```rust
let router = routing::Router::new(&cfg);

let state = AppState {
    client: Client::new(),
    config: Arc::new(cfg),
    alias_map: Arc::new(alias_map),
    router: Arc::new(router),
};
```

Log the routing decision at `INFO` level, including which path was taken (explicit alias, rule match, or default):

```rust
tracing::info!(
    model = ?requested_model,
    backend = %backend_url,
    stream = is_stream,
    "routing request"
);
```

### Step 6 — Run `cargo build --release`

Run `cargo build --release`. Resolve any compilation errors before proceeding.

### Step 7 — Write and run routing unit tests

Add a `#[cfg(test)]` module to `src/routing/mod.rs` with the following tests:

1. **`test_explicit_alias_wins`**: Create a `Router` with a rule that would match the message content, but pass an explicit alias that is also in the alias map. Assert the explicit alias URL is returned.
2. **`test_rule_match`**: Pass no explicit alias (or an unknown one) and a message containing a keyword from a configured rule. Assert the rule's model URL is returned.
3. **`test_priority_order`**: Configure two rules whose patterns both match the message content. Assert the rule with the lower priority number is used.
4. **`test_default_fallback`**: Pass no explicit alias and a message with no content matching any rule. Assert the default model URL is returned.

Run `cargo test` and confirm all four tests pass.

## Decisions

### Decision 1 — Rules stored in config.toml; not hardcoded in Rust

**Rationale:** The optimal routing heuristics depend on the models installed, their strengths, and the user's workflow. Hardcoding rules in Rust requires a recompile to adjust them. Declaring them in `config.toml` lets the user tune routing without touching the codebase.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Hardcoded keyword list in Rust (as in the original Ariadne code) | Requires recompile to change; the patterns in the original code were too coarse (e.g. routing "why does this code edit fail" to the 32B reasoning model instead of 14B coder) |
| Separate routing config file (routing.toml) | Splits configuration across two files; a single `config.toml` is simpler for users editing both model aliases and routing rules together |

**Consequences:** Users are responsible for maintaining `config.toml`. Poorly written regex patterns may produce unexpected routing. A future specification may add a `moeb run` subcommand that validates the config.

### Decision 2 — Priority chain: explicit alias → content analysis → default

**Rationale:** An explicit alias in the request body expresses clear client intent and must never be overridden. Content analysis is the value-add for clients (like Claude Code) that send a generic or absent model name. The default is the last resort that guarantees a response.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Content analysis always runs, overriding explicit aliases | Violates client intent; a developer testing a specific model via its alias would have their request silently rerouted |
| No default; return 400 if no rule matches | Too strict; a config without rules for every possible request type would fail many legitimate requests |

**Consequences:** A client that specifies a valid alias will always reach its intended backend regardless of message content. Content routing is a convenience feature for clients that do not specify a model.

### Decision 3 — Rules are sorted by `priority` (ascending integer) at startup; lower number = higher priority

**Rationale:** Numeric priority is unambiguous and allows rules to be declared in any order in `config.toml`. The sort happens once at startup, not per request.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Declaration order in config determines priority | Config files are edited by hand; declaration order is fragile and easy to accidentally change |
| Lexicographic priority key | Strings require careful naming conventions; integers are explicit |

**Consequences:** Two rules with the same priority number produce undefined relative ordering between them (whichever sort is stable wins). Authors should use distinct priority values.

### Decision 4 — Case-insensitive regex compiled at startup; invalid patterns silently skipped

**Rationale:** Routing patterns are matched against user-authored content which does not follow consistent casing. Case-insensitive matching avoids the need to enumerate case variants in the pattern. Compiling at startup amortises the compilation cost across all requests. An invalid regex in the config file should not crash the server; skipping it and logging a warning degrades gracefully.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Case-sensitive matching | Would miss "Reason through this" vs "reason through this"; too fragile |
| Compile regex per request | Unnecessary repeated work; patterns do not change at runtime |
| Fail startup on invalid regex | Stricter but crashes the entire server if the user makes a typo in config.toml; warning + skip is safer |

**Consequences:** A typo in a pattern silently disables that rule. The user must check server logs to discover misconfigured patterns. A future specification may add a `--validate-config` flag that errors on invalid patterns.

## Rubric

### Structured

| Name | Description | Threshold | Pass Condition |
|------|-------------|-----------|----------------|
| `cargo-build-clean` | `cargo build --release` completes with zero errors | Zero errors | `cargo build --release` exits 0 |
| `cargo-test-pass` | All four routing unit tests and the existing smoke test pass | Zero failures | `cargo test` exits 0 |
| `priority-chain-enforced` | The three-step priority chain (explicit alias → content analysis → default) is implemented as described | All three branches present | Code review: `Router::select` checks alias map first, then iterates rules if routing enabled, then falls back to default |
| `rules-from-config` | Routing rules are declared in `config.toml` only; no rules are hardcoded in Rust | Zero hardcoded patterns | Grep for string literals matching routing keywords in `src/routing/mod.rs` returns zero results |
| `no-drift` | This specification does not contradict any decision in `router.project-scaffold.md` or `router.transparent-proxy.md` | Zero contradictions | Manual review of parent decisions |
| `spec-schema-compliance` | All required frontmatter fields and body sections are present and correctly ordered | 100% | Review against `.moeb/spec-schema.yaml` |

### Qualitative

- `Router::select` must be a pure function: given the same inputs it returns the same output. It must not mutate state, call async functions, or produce side effects beyond `tracing::debug` logging.
- `extract_text` must handle messages whose `content` field is absent or non-string without panicking; it must skip such messages silently.
- The four unit tests must use an in-process `Router` constructed from a hand-built `Config`; they must not start an HTTP server or require running llama.cpp backends.
- The default `config.toml` routing rules written in Step 2 must be commented in the file to explain the intent of each rule, so a user reading the config understands what triggers each model.