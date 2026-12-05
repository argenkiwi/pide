//! Nodes of the pide graph.

mod build_image;
mod check_config;
mod detect_runtime;
mod ensure_containerfile;
mod ensure_prompt;
mod enter_host;
mod fail;
mod fetch_models;
mod finish;
mod launch;
mod resolve_target;
mod save_config;
mod select_models;

pub use build_image::{BuildImageNode, BuildImageOutcome};
pub use check_config::{CheckConfigNode, CheckConfigOutcome};
pub use detect_runtime::{DetectRuntimeNode, DetectRuntimeOutcome};
#[cfg(test)]
pub use ensure_containerfile::{BASE_CONTAINERFILE, GITIGNORE};
pub use ensure_containerfile::{EnsureContainerfileNode, EnsureContainerfileOutcome};
#[cfg(test)]
pub use ensure_prompt::PROMPT;
pub use ensure_prompt::{EnsurePromptNode, EnsurePromptOutcome};
pub use enter_host::{EnterHostNode, EnterHostOutcome};
pub use fail::{FailNode, FailOutcome};
pub use fetch_models::{FetchModelsNode, FetchModelsOutcome};
pub use finish::{FinishNode, FinishOutcome};
pub use launch::{LaunchNode, LaunchOutcome};
pub use resolve_target::{ResolveTargetNode, ResolveTargetOutcome};
pub use save_config::{SaveConfigNode, SaveConfigOutcome};
pub use select_models::{SelectModelsNode, SelectModelsOutcome};

use std::path::Path;

use crate::ports::Files;
use crate::state::State;

/// Records `message` as the reason the graph is heading to `Fail`, which prints it.
pub(crate) fn fail(state: &mut State, message: impl Into<String>) {
    state.error = Some(message.into());
}

/// Writes `contents` to `path`, or records why it could not be written.
pub(crate) fn write_or_fail(
    files: &mut impl Files,
    state: &mut State,
    path: &Path,
    contents: &str,
) -> bool {
    match files.write(path, contents) {
        Ok(()) => true,
        Err(e) => {
            fail(state, format!("Could not write {}: {e}", path.display()));
            false
        }
    }
}
