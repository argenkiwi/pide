# PiDE

**Pi Development Environment**: spin up a containerised [Pi](https://github.com/badlogic/pi-mono) coding agent for any project, backed by a local LLM such as Ollama or LM Studio.

PiDE targets a project folder (the current folder unless you give another), checks your container engine, asks which models to make available, and drops you into Pi inside a container with the project mounted at `/workspace`. Everything it creates lives under `<project>/.pide/`.

## Requirements

- [Podman](https://podman.io) (preferred) or Docker, installed and running
- A local LLM server reachable from the host, e.g. [Ollama](https://ollama.com) or [LM Studio](https://lmstudio.ai)
- Rust 1.85 or later, to build from source

## Install

```bash
cargo install --git https://github.com/argenkiwi/pide
```

## Usage

```bash
pide [--host <host[:port]>] [target]

pide                          # set up and launch for the current folder
pide path/to/project          # or for another folder
pide --host gpu-box.lan       # use the LLM server at http://gpu-box.lan:11434
pide --host localhost:1234    # e.g. LM Studio on this machine
```

`--host` takes the host and an optional port of the LLM server; the scheme is always `http` and the port defaults to Ollama's `11434`. It overrides the server saved by a previous run, and the new value is saved for the next one.

On the first run PiDE writes the base `Containerfile`, asks for your LLM server address (unless `--host` is given), builds the image and launches Pi. On every run it asks the server which models it offers right now and lets you pick one or more: numbers such as `1,3`, ranges such as `1-3`, or `all`. Models picked last time are marked, and pressing Enter keeps those still available. Changing the server or the models never needs an image rebuild.

### What PiDE creates

```text
.pide/
  Containerfile        Image definition; the /containerfile slash command adds project dependencies
  .gitignore           Keeps Pi's session history out of version control
  pi/
    models.json        One provider, pointing at your LLM server and listing the selected models
    settings.json      Default provider and model
    prompts/           Slash commands, e.g. containerfile.md
    sessions/          Pi's session history
```

The full behaviour is in [`specs/pide.md`](specs/pide.md).

## How it is built

PiDE is a single [`anda`](https://github.com/argenkiwi/anda) graph: small synchronous nodes (`src/nodes/`) are wired together by their outcomes in `src/main.rs`. Every side effect goes through narrow port traits (`src/ports/`), implemented by `SystemEnv` for the real world and by `ScriptedEnv` in tests (`src/env/`). See [`AGENTS.md`](AGENTS.md) for the conventions.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Releasing

PiDE follows [semantic versioning](https://semver.org). To release: update `version` in `Cargo.toml` and `CHANGELOG.md`, commit, then push a tag `vX.Y.Z`. The release workflow builds binaries and publishes a GitHub Release.

## Licence

MIT. See [`LICENSE`](LICENSE).
