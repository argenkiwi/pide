# Agent instructions

This is an [`anda`](https://github.com/argenkiwi/anda) project: a CLI built as a single typed graph of small, tested nodes in `src/graph.rs`. It follows the same layout as `azk`.

## Layout

- **`src/main.rs`**: Thin entry point: builds `SystemEnv` and `State`, runs `pide_graph()`, and maps the exit to `exit_code()`.
- **`src/lib.rs`**: Declares the modules and re-exports `Id`, `pide_graph`, `exit_code`, `State` and `SystemEnv`.
- **`src/graph.rs`**: Declares `enum Id` (every node position), `fn node<E>(id: Id) -> Routed<State, E, Id>`, `pide_graph()`, `exit_code()`, and full-graph tests. `ResolveTarget` is the entry node.
- **`src/state.rs`**: Defines the shared `State` struct passed between nodes, and `Previous` (last run's choices).
- **`src/layout.rs`, `src/pi_config.rs`, `src/server_url.rs`**: Pure helpers: paths under `.pide/` and image naming, Pi's `models.json`/`settings.json`, and server URL parsing and container translation.
- **`src/ports/`**: Narrow `&mut self` effect traits (`Console`, `Prompt`, `Files`, `Engine`, `LlmServer`, `Host`), one trait per file.
- **`src/env/`**: `SystemEnv` (production I/O in `system.rs`, delegating to `container.rs`, `files.rs`, `git.rs`, `llm.rs`, `terminal.rs`) and `ScriptedEnv` (in-memory test double in `scripted.rs`). Only `src/env/` may perform I/O or depend on I/O crates (`ureq`) directly.
- **`src/nodes/`**: One file per node, exporting `<Name>Node` and `<Name>Outcome` from `src/nodes/mod.rs`. Nodes implement `anda::Node<State, E>`, bounding `E` only by the ports they use.
- **`SPECS.md`**: Plain-language specification of the invocation, files, nodes and shared state. Update it in the same commit as graph or node changes.

## Conventions

- **Errors are outcomes**: `anda::Node::run` is synchronous and infallible. Failures record a user-facing message with `fail(&mut state, msg)` (or `write_or_fail` for file writes) and return a failure outcome routed to `Id::Fail`, which prints it to stderr. Only reaching `Id::Fail` exits `1`.
- **Routers are exhaustive**: write every router as a `match` over the node's outcomes, with no `_ =>` catch-all, so an unrouted outcome is a compile error.
- **Testing**: node unit tests and full-graph tests both run against `ScriptedEnv`; set its public fields (lines typed, model lists, files, engine behaviour) and assert on what it recorded.
- **Verify**: Finish with `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --check`.
- **anda** is pinned by git rev in `Cargo.toml` because its API is pre-1.0; keep it on the same rev as `azk` unless there is a reason to move both.
