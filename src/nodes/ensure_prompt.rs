use anda::Node;

use super::write_or_fail;
use crate::layout;
use crate::ports::{Console, Files};
use crate::state::State;

/// The `/containerfile` slash command: Pi adds the project's dependencies to the Containerfile.
pub const PROMPT: &str = r#"---
description: Add this project's toolchain and dependencies to .pide/Containerfile
---
Update `.pide/Containerfile` so this container has everything needed to build, test and run this project.

1. Work out what the project needs. Look at its manifests and lockfiles (for example `Cargo.toml`, `package.json`, `pyproject.toml`, `requirements.txt`, `go.mod`, `Gemfile`, `pom.xml`, `build.gradle`), its toolchain files (`rust-toolchain.toml`, `.nvmrc`, `.python-version`, `.tool-versions`), and its build scripts, Makefiles and CI configuration.
2. Edit `.pide/Containerfile` to install the toolchains, system packages and command-line tools the project needs. Where the project declares a version, use that version.
3. Put your changes between the `Project dependencies` markers. Keep the base layers that Pi depends on: the Node runtime, the Pi coding agent, the git `safe.directory` setting, `WORKDIR /workspace` and `ENTRYPOINT ["pi"]`.
4. Don't `COPY` project files into the image. The project is mounted at `/workspace` when the container runs, and the build context contains only `.pide/`.
5. Briefly explain what you added and why.

You can't rebuild the image from inside the container. When you're done, tell the user to exit Pi and run pide again: it rebuilds the image because the Containerfile changed.

$@
"#;

/// Where [`EnsurePromptNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum EnsurePromptOutcome {
    /// The `/containerfile` prompt exists.
    Ready,
    /// It could not be written; the error is recorded.
    Failed,
}

/// Installs the `/containerfile` slash command in the project's Pi configuration if it is
/// missing, leaving a customised one untouched.
pub struct EnsurePromptNode;

impl<E: Console + Files> Node<State, E> for EnsurePromptNode {
    type Outcome = EnsurePromptOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, EnsurePromptOutcome) {
        let path = layout::containerfile_prompt(&state.target);
        if !env.exists(&path) {
            if !write_or_fail(env, &mut state, &path, PROMPT) {
                return (state, EnsurePromptOutcome::Failed);
            }
            env.write_line("Added the /containerfile command to Pi.");
        }
        (state, EnsurePromptOutcome::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;
    use std::path::{Path, PathBuf};

    const PATH: &str = "/p/.pide/pi/prompts/containerfile.md";

    fn state() -> State {
        State {
            target: PathBuf::from("/p"),
            ..State::default()
        }
    }

    #[test]
    fn writes_the_prompt_forwarding_arguments() {
        let mut env = ScriptedEnv::default();

        let (_, outcome) = EnsurePromptNode.run(state(), &mut env);

        assert_eq!(outcome, EnsurePromptOutcome::Ready);
        assert!(env.file(Path::new(PATH)).unwrap().ends_with("$@\n"));
    }

    #[test]
    fn leaves_a_customised_prompt_alone() {
        let mut env = ScriptedEnv::default().with_file(PathBuf::from(PATH), "mine");

        let (_, outcome) = EnsurePromptNode.run(state(), &mut env);

        assert_eq!(outcome, EnsurePromptOutcome::Ready);
        assert_eq!(env.file(Path::new(PATH)), Some("mine"));
    }

    #[test]
    fn records_a_write_failure() {
        let mut env = ScriptedEnv {
            fail_writes: true,
            ..ScriptedEnv::default()
        };

        let (state, outcome) = EnsurePromptNode.run(state(), &mut env);

        assert_eq!(outcome, EnsurePromptOutcome::Failed);
        assert!(state.error.is_some());
    }
}
