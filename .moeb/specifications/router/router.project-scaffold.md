---
domain: router
slug: project-scaffold
status: active
---

# Project Scaffold

## Raw Requirement

Remove all existing source files under `src/` and start the Ariadne project from scratch with a clean Rust workspace. The new project must compile with `cargo build --release` and contain the correct dependency tree and module skeleton for subsequent specifications to build upon. No business logic is introduced by this specification.

## Description

The existing `src/` contents (`main.rs`, `router.rs`, `models.rs`, `vram.rs`) are deleted and replaced with a clean module layout: `src/main.rs`, `src/config.rs`, `src/proxy.rs`, and `src/routing/mod.rs`. Each module is an empty stub — it declares the module publicly but contains no logic. `Cargo.toml` is rewritten with the exact dependency set required by all three router specifications. The project must compile cleanly with no warnings on `cargo build --release` before this specification is considered complete.

```mermaid
graph TD
    CARGO[Cargo.toml\naxum · tokio · serde · reqwest · tracing · toml]
    MAIN[src/main.rs\nentry point stub]
    CONFIG[src/config.rs\nempty module stub]
    PROXY[src/proxy.rs\nempty module stub]
    ROUTING[src/routing/mod.rs\nempty module stub]

    CARGO --> MAIN
    MAIN --> CONFIG
    MAIN --> PROXY
    MAIN --> ROUTING
```

## Backlinks

### Parents

| Label | Path | Purpose |
|-------|------|---------|
| Harness README | .moeb/README.md | Root index and policy document; this is the first specification in the harness |

### External

*(none)*

## Steps

### Step 1 — Remove existing source files

Delete the four existing Rust source files using `run_command`:

```
del src\main.rs src\router.rs src\models.rs src\vram.rs
```

If any file does not exist, continue without error — the goal is an empty `src/` directory.

### Step 2 — Rewrite `Cargo.toml`

Write the following content to `Cargo.toml`, replacing the file entirely:

```toml
[package]
name = "ariadne"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "ariadne"
path = "src/main.rs"

[dependencies]
axum = { version = "0.7", features = ["full"] }
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
reqwest = { version = "0.12", features = ["json", "stream"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
toml = "0.8"
```

### Step 3 — Create `src/main.rs`

Write the following minimal entry point that declares the three sibling modules and contains an empty async main:

```rust
mod config;
mod proxy;
mod routing;

#[tokio::main]
async fn main() {}
```

### Step 4 — Create `src/config.rs`

Write an empty module stub:

```rust
// Config types — populated by router.transparent-proxy specification.
```

### Step 5 — Create `src/proxy.rs`

Write an empty module stub:

```rust
// Proxy logic — populated by router.transparent-proxy specification.
```

### Step 6 — Create `src/routing/mod.rs`

Create the `src/routing/` directory and write an empty module stub:

```rust
// Content-aware routing — populated by router.content-routing specification.
```

### Step 7 — Verify compilation

Run `cargo build --release` via `run_command`. The build must complete with exit code 0 and zero errors. Warnings about unused imports or empty modules are acceptable at this stage. If the build fails, diagnose the error and fix it before marking this specification complete.

## Decisions

### Decision 1 — Four-module layout: main, config, proxy, routing

**Rationale:** Each subsequent specification owns exactly one module. `config` owns data structures and deserialisation. `proxy` owns the HTTP forwarding logic. `routing` owns the model-selection algorithm. `main` owns startup wiring only. This one-concern-per-module layout allows each spec to be implemented and reviewed in isolation without touching code owned by another spec.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| Single-file implementation (all logic in main.rs) | Subsequent specs would need to edit the same file simultaneously, creating merge conflicts and making each spec harder to review in isolation |
| Feature-per-folder layout (proxy/, routing/) with multiple files each | Premature for the current scope; the proxy and routing concerns each fit in a single file at this stage |

**Consequences:** Each subsequent specification targets exactly one module file. A specification may not create files outside its designated module without explicitly superseding this decision.

### Decision 2 — `reqwest` with `stream` feature as the HTTP client

**Rationale:** The transparent-proxy specification requires byte-level streaming passthrough of SSE responses. `reqwest` with the `stream` feature provides `Response::bytes_stream()` which can be piped directly into an `axum::body::Body::from_stream`, giving a zero-copy streaming path with no intermediate buffering.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| `hyper` directly | Requires manual connection management; `reqwest` provides an ergonomic async wrapper with the same underlying capability |
| `ureq` (synchronous) | Synchronous; incompatible with the Tokio async runtime required by Axum |

**Consequences:** `reqwest 0.12` is locked as the HTTP client for all specifications in this harness. If the streaming passthrough approach changes, this dependency decision must be revisited via a superseding specification.

### Decision 3 — `toml` crate for configuration deserialisation

**Rationale:** TOML is the native configuration format for Rust projects (established by Cargo itself). Using the `toml` crate with `serde::Deserialize` produces the least friction for a Rust audience reading or editing `config.toml`.

**Rejected alternatives:**

| Option | Reason Rejected |
|--------|----------------|
| `serde_yaml` / YAML config | No advantage for a Rust project; TOML is already in the Rust ecosystem's muscle memory |
| Environment variables only | Insufficient for expressing a list of model aliases with their associated URLs |

**Consequences:** All configuration is read from a TOML file. The schema of that file is defined by the `router.transparent-proxy` specification.

## Rubric

### Structured

| Name | Description | Threshold | Pass Condition |
|------|-------------|-----------|----------------|
| `cargo-build-clean` | `cargo build --release` completes with exit code 0 | Zero errors | Run `cargo build --release` via run_command; exit code is 0 |
| `no-src-leftovers` | None of the four original source files (`router.rs`, `models.rs`, `vram.rs` and the original `main.rs`) remain in `src/` | Zero old files present | List `src/` directory; confirm only `main.rs`, `config.rs`, `proxy.rs`, and `routing/mod.rs` are present |
| `spec-schema-compliance` | All required frontmatter fields and body sections are present and correctly ordered | 100% | Manual review against `.moeb/spec-schema.yaml` |

### Qualitative

- The four stub files must contain no business logic — only a comment indicating which specification will populate each file.
- `src/main.rs` must declare all three sibling modules (`config`, `proxy`, `routing`) so that subsequent specifications do not need to modify `main.rs` to introduce their module.
- `Cargo.toml` must contain no dependencies beyond those listed in Step 2; no crates are added speculatively.