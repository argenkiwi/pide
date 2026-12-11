use std::ops::RangeInclusive;

use anda::Node;

use super::fail;
use crate::ports::{Console, Engine, Host};
use crate::state::State;
use crate::{layout, server_url};

/// Exit codes podman and docker use for their own failures, rather than the container's:
/// 125 for an engine error, 126 and 127 when the entry point cannot be run.
const ENGINE_ERROR_CODES: RangeInclusive<i32> = 125..=127;

/// Host git settings passed into the container as environment variables.
const GIT_IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "user.name"),
    ("GIT_AUTHOR_EMAIL", "user.email"),
    ("GIT_COMMITTER_NAME", "user.name"),
    ("GIT_COMMITTER_EMAIL", "user.email"),
];

/// Environment that turns off Pi's telemetry and update check.
const PI_ENV: [&str; 2] = ["PI_TELEMETRY=0", "PI_SKIP_VERSION_CHECK=1"];

/// Where [`LaunchNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum LaunchOutcome {
    /// Pi ran and exited, whatever its own exit code.
    Exited,
    /// The container could not be started; the error is recorded.
    Failed,
}

/// Runs Pi in the project's container, with the project and Pi's configuration mounted.
pub struct LaunchNode;

impl<E: Console + Engine + Host> Node<State, E> for LaunchNode {
    type Outcome = LaunchOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, LaunchOutcome) {
        let engine = state.runtime.clone();
        let args = run_args(&state, env);
        env.write_line(&format!("Starting Pi in {}...", state.image));
        match env.run(&engine, &args) {
            Err(e) => {
                fail(&mut state, format!("Could not run {engine}: {e}"));
                (state, LaunchOutcome::Failed)
            }
            Ok(Some(code)) if ENGINE_ERROR_CODES.contains(&code) => {
                fail(
                    &mut state,
                    format!("{engine} could not start the container (exit code {code})."),
                );
                (state, LaunchOutcome::Failed)
            }
            // Pi's own exit code, including Ctrl-C, still means the session ran.
            Ok(_) => (state, LaunchOutcome::Exited),
        }
    }
}

/// The engine's `run` arguments.
fn run_args(state: &State, env: &mut impl Host) -> Vec<String> {
    let target = &state.target;
    let mut args: Vec<String> = vec!["run".into(), "--rm".into(), "--interactive".into()];
    if env.is_terminal() {
        args.push("--tty".into());
    }
    args.extend([
        "--volume".into(),
        format!("{}:{}:z", target.display(), layout::WORKSPACE),
        "--workdir".into(),
        layout::WORKSPACE.into(),
        "--volume".into(),
        format!(
            "{}:{}:z",
            layout::pi_dir(target).display(),
            layout::PI_AGENT_DIR
        ),
        "--add-host".into(),
        format!("{}:host-gateway", server_url::CONTAINER_HOST),
    ]);
    for (var, key) in GIT_IDENTITY {
        if let Some(value) = env.git_config(key) {
            args.extend(["--env".into(), format!("{var}={value}")]);
        }
    }
    for var in PI_ENV {
        args.extend(["--env".into(), var.to_string()]);
    }
    args.push(state.image.clone());
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;
    use std::path::PathBuf;

    fn launch(env: &mut ScriptedEnv) -> (State, LaunchOutcome) {
        let state = State {
            target: PathBuf::from("/p"),
            runtime: "podman".into(),
            image: "pide-p-1234".into(),
            ..State::default()
        };
        LaunchNode.run(state, env)
    }

    #[test]
    fn mounts_the_project_and_config_and_passes_the_git_identity() {
        let mut env = ScriptedEnv::default();
        env.git.insert("user.name".into(), "Ada".into());

        let (_, outcome) = launch(&mut env);

        assert_eq!(outcome, LaunchOutcome::Exited);
        let args = &env.runs[0];
        let joined = args.join(" ");
        assert!(
            joined.starts_with("run --rm --interactive --tty "),
            "{joined}"
        );
        assert!(joined.contains("--volume /p:/workspace:z"));
        assert!(joined.contains("--volume /p/.pide/pi:/root/.pi/agent:z"));
        assert!(joined.contains("--add-host host.docker.internal:host-gateway"));
        assert!(joined.contains("--env GIT_AUTHOR_NAME=Ada"));
        assert!(joined.contains("--env GIT_COMMITTER_NAME=Ada"));
        assert!(!joined.contains("GIT_AUTHOR_EMAIL"));
        assert!(joined.contains("--env PI_TELEMETRY=0"));
        assert_eq!(args.last().map(String::as_str), Some("pide-p-1234"));
    }

    #[test]
    fn skips_the_tty_without_a_terminal() {
        let mut env = ScriptedEnv {
            terminal: false,
            ..ScriptedEnv::default()
        };

        launch(&mut env);

        assert!(!env.runs[0].contains(&"--tty".to_string()));
    }

    #[test]
    fn any_exit_code_of_pi_is_a_normal_exit() {
        for exit in [Some(1), Some(130), None] {
            let mut env = ScriptedEnv {
                exit,
                ..ScriptedEnv::default()
            };

            let (_, outcome) = launch(&mut env);

            assert_eq!(outcome, LaunchOutcome::Exited, "{exit:?}");
        }
    }

    #[test]
    fn engine_errors_fail() {
        let mut env = ScriptedEnv {
            exit: Some(125),
            ..ScriptedEnv::default()
        };
        let (state, outcome) = launch(&mut env);
        assert_eq!(outcome, LaunchOutcome::Failed);
        assert_eq!(
            state.error.as_deref(),
            Some("podman could not start the container (exit code 125).")
        );

        let mut env = ScriptedEnv {
            engine_broken: true,
            ..ScriptedEnv::default()
        };
        let (state, outcome) = launch(&mut env);
        assert_eq!(outcome, LaunchOutcome::Failed);
        assert!(state.error.unwrap().starts_with("Could not run podman"));
    }
}
