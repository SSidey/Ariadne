# Declarative Harness

> This harness governs the **Ariadne** project — a smart local-model router for llama.cpp backends.

A declarative specification harness for maintaining a consistent, coherent and structured record of requirements and design decisions that govern changes to the solution layer.

---

## Policies

The following policies govern all interaction with this harness. They apply to both human authors and agents operating on this repository.

**No drift.** Every specification must remain consistent with its parent specifications and any decisions they record. A child spec may not introduce behaviour that contradicts an inherited decision. If a proposed change would cause drift, it must not proceed.

**No modification of existing specifications.** Specifications are immutable once authored. An agent must never edit an existing specification file. If a requirement changes, a new specification must be created that supersedes the old one, with a backlink recording the relationship.

**Contradictions require human intervention.** If a proposed specification contradicts an existing decision — whether in a parent spec or elsewhere in the harness — the agent must stop, surface the contradiction explicitly, and wait for a human to resolve it before proceeding.

---

## Repository layers

This repository has two distinct layers with different roles.

**Meta-layer.** `README.md`, `spec-schema.yaml`, and `specifications/` are the harness infrastructure. They govern how changes are made. Agents must not land code changes inside any of these files or directories when implementing a specification.

**Target layer.** `src/` is where all code produced from specifications must be placed — whether new or replacing code that previously existed at the repository root.

**No inferred destinations.** If a specification does not explicitly reference `src/` as the destination for its artifacts, the agent must stop and seek clarification rather than choosing an alternative location.

---

## Specification requirements

All specification files must conform to the following conventions.

**Schema.** Every specification must be authored according to the structure defined in [`spec-schema.yaml`](./spec-schema.yaml). No field defined as required in the schema may be omitted.

**Location.** Specifications are stored under `specifications/<domain>/`. The domain folder name must be a single lowercase word or hyphenated phrase representing the feature or concern area.

**Naming convention.** Specification filenames must follow the pattern `<domain>.<slug>.md` where `<domain>` matches the containing folder name and `<slug>` is a concise kebab-case description of the specification's subject.

> Examples: `specifications/auth/auth.token-rotation.md`, `specifications/payments/payments.refund-flow.md`

**Registration.** Every specification must be registered in the [Specification index](#specification-index) at the time it is first authored. Registration must not be deferred to a later implementation step inside the specification. A specification that is not registered here is not considered part of the harness.

---

## AI-First Organisation

AI agents process source files as linear text blocks. Unlike human developers, agents
cannot use outline views, jump-to-definition, or collapsible sections to skip over
irrelevant code. Every line in a file the agent opens is a line of context consumed.
The following four principles minimise that cost.

**One concern per file.** Each source file implements exactly one identifiable concern.
When a file's responsibilities can be described with "and" — serialisation *and* parsing,
orchestration *and* schema loading, HTTP transport *and* response mapping — the file must
be split. The test for this principle: can the file's purpose be stated as a single
noun phrase without a conjunction? If not, split it.

**Context locality.** Code that is read or modified together lives in the same file.
If implementing a change to one feature requires opening more than two files, the code
is mis-organised. Refactor so that each feature's definition, usage, and supporting
helpers are co-located.

**Grep-discoverable names.** Every identifier — function, type, module, constant — is
specific enough that searching for it by name returns fewer than ten results across the
codebase. Generic names such as `process`, `handle`, `util`, `helper`, `common`, and
`base` are prohibited unless they are module-scoped and genuinely universal. The test:
if `grep <name> src/` returns more than ten hits, the name is too generic.

**No cross-cutting helpers.** A utility function lives in the same file as its only
caller. If a helper serves three or more callers in different modules, it is promoted to
a dedicated module with a precise name describing its purpose (e.g. `retry.rs`,
`auth_strip.rs`) — never to a generic `utils.rs`, `helpers.rs`, or `common.rs`.

These principles are enforced by the `ai-first-org` rubric criterion, which appears in
the spec baseline rubric and is verified by the spec agent at authoring time.

---

## How to use this harness

All specifications are authored according to [`spec-schema.yaml`](./spec-schema.yaml) and stored under `specifications/<domain>/`. The `src/` directory contains all artifacts produced from those specifications.

Agents should read this file first to orient, then follow links to the relevant specification before taking action.

---

## Specification index

Organised by domain. Add a new `###` subsection for each domain as it is introduced. Each row represents one specification file registered in the harness.

| Column | Content |
|--------|---------|
| **Name** | The human-readable title of the specification |
| **Description** | A single sentence describing the specification's subject and scope |
| **Path** | The relative path to the specification file from the repo root |

### router

| Name | Description | Path | Status |
|------|-------------|------|--------|
| Project Scaffold | Removes the existing broken source and establishes a clean Rust project skeleton with the correct dependency tree and module layout; project compiles but contains no business logic | [specifications/router/router.project-scaffold.md](specifications/router/router.project-scaffold.md) | active |
| Transparent Proxy | Implements a correct OpenAI-compatible transparent proxy that routes requests to llama.cpp backends by model alias defined in config.toml and returns all responses verbatim | [specifications/router/router.transparent-proxy.md](specifications/router/router.transparent-proxy.md) | active |
| Content Routing | Adds a content-aware model-selection layer so clients do not need to specify an alias; routing rules are declared in config.toml and the priority chain is: explicit alias → content analysis → configured default | [specifications/router/router.content-routing.md](specifications/router/router.content-routing.md) | active |

---

## Schema reference

All specification files must conform to the structure defined in [`spec-schema.yaml`](./spec-schema.yaml).