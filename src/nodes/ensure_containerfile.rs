use anda::Node;

use super::write_or_fail;
use crate::layout;
use crate::ports::{Console, Files};
use crate::state::State;

/// The Containerfile pide starts every project with: just enough to run Pi.
pub const BASE_CONTAINERFILE: &str = r#"# Development container for the Pi coding agent, created by pide.
# Run /containerfile in Pi to add this project's toolchain, then run pide again to rebuild.
FROM docker.io/library/node:24-bookworm-slim

RUN apt-get update \
  && apt-get install -y --no-install-recommends \
     bash ca-certificates curl fd-find git ripgrep unzip \
  && ln -s /usr/bin/fdfind /usr/local/bin/fd \
  && rm -rf /var/lib/apt/lists/*

ARG PI_VERSION=1.5.0
RUN npm install -g --ignore-scripts @earendil-works/pi-coding-agent@${PI_VERSION}

# The mounted project is owned by the host user, not root.
RUN git config --system --add safe.directory /workspace

# --- Project dependencies (managed by /containerfile) ---

# --- End of project dependencies ---

WORKDIR /workspace
ENTRYPOINT ["pi"]
"#;

/// Keeps Pi's session history out of version control.
pub const GITIGNORE: &str = "# Pi session history\npi/sessions/\n";

/// Where [`EnsureContainerfileNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum EnsureContainerfileOutcome {
    /// The Containerfile and `.gitignore` exist.
    Ready,
    /// One of them could not be written; the error is recorded.
    Failed,
}

/// Writes the base `.pide/Containerfile` and `.pide/.gitignore` if they are missing, leaving
/// existing files untouched.
pub struct EnsureContainerfileNode;

impl<E: Console + Files> Node<State, E> for EnsureContainerfileNode {
    type Outcome = EnsureContainerfileOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, EnsureContainerfileOutcome) {
        let containerfile = layout::containerfile(&state.target);
        if !env.exists(&containerfile) {
            if !write_or_fail(env, &mut state, &containerfile, BASE_CONTAINERFILE) {
                return (state, EnsureContainerfileOutcome::Failed);
            }
            env.write_line(&format!(
                "Created {} with the base image for Pi.",
                containerfile.display()
            ));
        }
        let gitignore = layout::gitignore(&state.target);
        if !env.exists(&gitignore) && !write_or_fail(env, &mut state, &gitignore, GITIGNORE) {
            return (state, EnsureContainerfileOutcome::Failed);
        }
        (state, EnsureContainerfileOutcome::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;
    use std::path::{Path, PathBuf};

    fn state() -> State {
        State {
            target: PathBuf::from("/p"),
            ..State::default()
        }
    }

    #[test]
    fn writes_both_files_when_missing() {
        let mut env = ScriptedEnv::default();

        let (_, outcome) = EnsureContainerfileNode.run(state(), &mut env);

        assert_eq!(outcome, EnsureContainerfileOutcome::Ready);
        assert_eq!(
            env.file(Path::new("/p/.pide/Containerfile")),
            Some(BASE_CONTAINERFILE)
        );
        assert_eq!(env.file(Path::new("/p/.pide/.gitignore")), Some(GITIGNORE));
        assert_eq!(env.printed.len(), 1);
    }

    #[test]
    fn leaves_existing_files_untouched() {
        let mut env = ScriptedEnv::default()
            .with_file(PathBuf::from("/p/.pide/Containerfile"), "FROM custom")
            .with_file(PathBuf::from("/p/.pide/.gitignore"), "mine");

        let (_, outcome) = EnsureContainerfileNode.run(state(), &mut env);

        assert_eq!(outcome, EnsureContainerfileOutcome::Ready);
        assert_eq!(
            env.file(Path::new("/p/.pide/Containerfile")),
            Some("FROM custom")
        );
        assert_eq!(env.file(Path::new("/p/.pide/.gitignore")), Some("mine"));
        assert!(env.printed.is_empty());
    }

    #[test]
    fn records_a_write_failure() {
        let mut env = ScriptedEnv {
            fail_writes: true,
            ..ScriptedEnv::default()
        };

        let (state, outcome) = EnsureContainerfileNode.run(state(), &mut env);

        assert_eq!(outcome, EnsureContainerfileOutcome::Failed);
        assert!(
            state
                .error
                .unwrap()
                .starts_with("Could not write /p/.pide/Containerfile")
        );
    }
}
