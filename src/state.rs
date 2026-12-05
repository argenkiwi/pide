use std::path::PathBuf;

/// The models and default model a previous run saved, used only to pre-select choices.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Previous {
    pub models: Vec<String>,
    pub model: Option<String>,
}

/// Shared state passed through every node of the pide graph. See `specs/pide.md`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// Command-line arguments, without the program name.
    pub args: Vec<String>,
    /// The absolute path of the project folder.
    pub target: PathBuf,
    /// The container engine in use (`podman` or `docker`).
    pub runtime: String,
    /// The LLM server URL, from `--host`, the saved config or the user's input, in that order.
    pub host_url: Option<String>,
    /// The same URL as seen from inside the container.
    pub container_url: String,
    /// The model identifiers the server reports at this moment.
    pub models: Vec<String>,
    /// The model identifiers chosen for the session, a subset of `models`.
    pub selected: Vec<String>,
    /// The default model identifier, a member of `selected`.
    pub model: String,
    pub previous: Previous,
    /// The name of the project's image.
    pub image: String,
    /// Why the graph is heading to `Fail`, already worded for the user.
    pub error: Option<String>,
}

impl State {
    pub fn new(args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            args: args.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// The server URL, or empty if none is known yet.
    #[must_use]
    pub fn host_url(&self) -> &str {
        self.host_url.as_deref().unwrap_or_default()
    }
}
