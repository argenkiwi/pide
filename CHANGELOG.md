# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com), and the project uses [semantic versioning](https://semver.org).

## [Unreleased]

### Added
- `--host <host[:port]>` parameter for the LLM server (always `http`, port defaults to `11434`); it overrides and replaces the saved server.
- Multi-model selection: pick one or more models (`1,3`, `1-3` or `all`); every selected model is listed in `models.json`, and the default goes in `settings.json`.

### Changed
- The server and its models are reviewed on every run: a configured project now fetches the current model list and asks for a selection, with last run's choices marked and kept on Enter.
- The summary after Pi exits lists the project, the server and the models, marking the default.
- Rebuilt as a single [`anda`](https://github.com/argenkiwi/anda) graph with the azk layout: synchronous nodes, effect ports with `SystemEnv`/`ScriptedEnv`, and errors as outcomes routed to `Fail`. `tokio`, `reqwest` and `thiserror` were replaced by `ureq` and the standard library.
- Removed the `xtask` workspace member and the `cargo ambler` alias.

## [0.1.0]

### Added
- First standalone release, extracted from the `pide` walk in ambler-rs: containerised Pi agent backed by a local LLM, configured under `.pide/`.
