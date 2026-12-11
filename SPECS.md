# Program Specifications

Pide (Pi Development Environment) quickly sets up a containerised development environment for a code project. Inside the container, the Pi coding agent talks to a local LLM server such as Ollama or LM Studio. Pide targets a project folder, which is the current folder unless another one is given, and keeps everything it creates under `<target>/.pide/`.

The LLM server and the models available to Pi are reviewed on every run, so changing hosts or a changing set of models is a matter of a parameter and a quick selection, never an image rebuild.

Invocation: `pide [--host <host[:port]>] [target]`

- `target`: the project folder (optional, defaults to the current folder).
- `--host <host[:port]>`: the host and port of the LLM server's base URL (optional). The scheme is always `http`. If the port is omitted, the Ollama port (`11434`) is used. When given, it overrides the host saved by a previous run, and the new value is saved for the next one.

Files kept under `.pide/`:

- `Containerfile`: the image definition. It starts with the base layers needed to run Pi, and the `/containerfile` slash command adds the project's own dependencies to it.
- `.gitignore`: keeps Pi's session history out of version control.
- `pi/`: Pi's agent configuration, mounted into the container, so changing the server or models never requires an image rebuild.
  - `models.json`: one provider, pointing at the LLM server and listing the models selected for the session.
  - `settings.json`: the default provider and model.
  - `prompts/containerfile.md`: the `/containerfile` slash command.
  - `sessions/`: Pi's session history, written by Pi while it runs.

## Nodes

### Resolve Target
- Initial node of the application.
- Reads the optional `--host` parameter and the optional target folder argument, and uses the current folder if none is given.
- If `--host` is given, it validates it (a non-empty host, with an optional numeric port between 1 and 65535) and records the resulting URL as `host_url`.
- If the host parameter is malformed, it records an error and transitions to `FAIL`.
- If the folder exists, it records its absolute path and transitions to `DETECT_RUNTIME`.
- If the folder does not exist, it records an error and transitions to `FAIL`.

### Detect Runtime
- Picks the container engine: `podman` if it is installed, otherwise `docker`.
- Checks that the chosen engine is running and responding.
- If neither engine is installed, it records an error with installation guidance and transitions to `FAIL`.
- If the engine is installed but not running, it records an error with a hint on starting it (`podman machine start` or starting Docker Desktop) and transitions to `FAIL`.
- If the engine is ready, it transitions to `ENSURE_CONTAINERFILE`.

### Ensure Containerfile
- Checks for `.pide/Containerfile` in the target folder.
- If it is missing, it writes the base Containerfile and informs the user. The base image:
  - starts from a slim Debian image with the Node runtime;
  - installs git, ca-certificates, curl, ripgrep and fd;
  - installs the Pi coding agent globally;
  - marks `/workspace` as a safe git directory, because the mounted project is owned by the host user;
  - uses `/workspace` as its working directory and runs Pi as its entry point.
- If `.pide/.gitignore` is missing, it writes one that ignores `pi/sessions/`.
- Leaves existing files untouched.
- Transitions to `CHECK_CONFIG`.

### Check Config
- Reads `.pide/pi/models.json` and `.pide/pi/settings.json`, if they exist, to recover the previous session's choices. These are only defaults: the server and models are always confirmed in the following nodes.
- If the files are readable and define a provider with a server URL, it records the previously saved models and default model, and, converting the container URL back (`host.docker.internal` becomes `localhost`), the saved server URL.
- Missing, unreadable or incomplete files are not an error: the corresponding defaults are simply empty.
- If `host_url` was set by `--host`, it keeps that value over the saved one.
- If a `host_url` is known (from the parameter or the saved config), it transitions to `FETCH_MODELS`.
- Otherwise, it informs the user that setup is needed and transitions to `ENTER_HOST`.

### Enter Host
- Prompts the user for the LLM server URL, with Ollama (`http://localhost:11434`) and LM Studio (`http://localhost:1234`) shown as examples.
- If the input is empty, it uses the Ollama default and transitions to `FETCH_MODELS`.
- If the URL is valid, it records it and transitions to `FETCH_MODELS`.
- If the URL is malformed, it displays an error message and transitions to `ENTER_HOST`.
- If input ends without a URL, it records an error and transitions to `FAIL`.

### Fetch Models
- Requests the list of models currently available from the server's OpenAI-compatible endpoint (`<url>/v1/models`). This happens on every run, so the list always reflects what the server offers at that moment.
- If the server cannot be reached or returns an error, it displays the error (including the URL tried, so a stale saved host is easy to spot) and transitions to `ENTER_HOST`.
- If the server reports no models, it suggests pulling or loading one and transitions to `ENTER_HOST`.
- If models are available, it records them as `models` and transitions to `SELECT_MODELS`.

### Select Models
- Displays the available models as a numbered list, marking those that were selected in the previous session, and prompts the user to pick one or more of them (numbers separated by commas or spaces, ranges such as `1-3` allowed, or `all`).
- If the input is empty and at least one previously selected model is still available, it keeps those. If none are, it displays an error message and transitions to `SELECT_MODELS`.
- If the input is a valid selection, it records the chosen models as `selected`. The default model is the previous default if it is still selected, otherwise the first selected model. It then transitions to `SAVE_CONFIG`.
- If any number is not a number or is out of range, it displays an error message and transitions to `SELECT_MODELS`.
- If input ends without a choice, it records an error and transitions to `FAIL`.

### Save Config
- Derives the URL the container uses to reach the server: `localhost` and `127.0.0.1` are replaced with `host.docker.internal`.
- Writes `.pide/pi/models.json` with a single provider. The provider uses the container URL, the OpenAI-compatible completions API and a placeholder API key, has developer-role messages disabled (which Ollama requires), and lists every selected model with zero cost.
- Writes `.pide/pi/settings.json`, making that provider and the default model the defaults. The remaining selected models stay available for switching inside Pi.
- Rewrites both files on every run, so the saved state always matches the session about to start.
- Transitions to `ENSURE_PROMPT`.

### Ensure Prompt
- Checks for `.pide/pi/prompts/containerfile.md`.
- If it is missing, it writes the prompt behind the `/containerfile` slash command. The prompt instructs Pi to:
  - inspect the project's manifests, lockfiles and toolchain files (for example `Cargo.toml`, `package.json`, `pyproject.toml`, `go.mod`, `.tool-versions`);
  - add the toolchains, system packages and tools the project needs to `.pide/Containerfile`, keeping the base layers that Pi depends on;
  - match versions the project already declares;
  - tell the user to exit and run pide again so the image is rebuilt.
- Appends `$@` to the prompt so arguments passed to `/containerfile` are forwarded as additional instructions.
- Leaves an existing prompt untouched, so the user can customise it.
- Transitions to `BUILD_IMAGE`.

### Build Image
- Derives the image name from the target folder's name plus a short hash of its absolute path, so different projects with the same folder name don't share an image.
- Computes a hash of the Containerfile's contents and compares it with the one labelled on the existing image, if any.
- If the hashes match, it skips the build and transitions to `LAUNCH`.
- Otherwise, it builds the image (showing the build output) and labels it with the new hash.
- If the build succeeds, it transitions to `LAUNCH`.
- If the build fails, it records the error and transitions to `FAIL`.

### Launch
- Runs the image as an interactive container, using a terminal when one is attached, and removes the container when it exits.
- Mounts the target folder at `/workspace` and `.pide/pi` as Pi's agent configuration folder, using the `:z` flag so shared SELinux labels permit container writes.
- Maps `host.docker.internal` to the host so the container can reach the LLM server.
- Passes the host's git author and committer name and email to the container.
- Disables Pi's telemetry and update check.
- Waits for Pi to exit.
- If the container exits normally (whatever Pi's own exit code), it transitions to `FINISH`.
- If the container cannot be started or exits with an engine error, it records the error and transitions to `FAIL`.

### Finish
- Termination node.
- Displays the project, the server and the models that were made available (marking the default), and a reminder that changes made with `/containerfile` take effect on the next run.
- Terminates successfully.

### Fail
- Termination node.
- Displays the recorded error.
- Terminates unsuccessfully.

## Shared State

The shared state consists of:
- `target`: The absolute path of the project folder.
- `runtime`: The container engine in use (podman or docker).
- `host_url`: The LLM server URL, from `--host`, the saved config or the user's input, in that order of precedence.
- `container_url`: The same URL as seen from inside the container.
- `models`: The model identifiers the server reports at this moment.
- `selected`: The model identifiers chosen for the session (one or more, a subset of `models`).
- `model`: The default model identifier (a member of `selected`).
- `previous`: The models and default model saved by the previous run, used only to pre-select choices.
- `image`: The name of the project's image.
- `error`: The message displayed by `FAIL`.
