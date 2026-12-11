use anda::Node;

use super::fail;
use crate::ports::Engine;
use crate::state::State;

/// Engines pide can drive, in order of preference.
const ENGINES: [&str; 2] = ["podman", "docker"];

/// Where [`DetectRuntimeNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum DetectRuntimeOutcome {
    /// An engine is installed and running; the runtime is recorded.
    Ready,
    /// No engine is installed, or the preferred one is not running; the error is recorded.
    Unavailable,
}

/// Picks the container engine, podman if installed, otherwise docker, and checks it is running.
pub struct DetectRuntimeNode;

impl<E: Engine> Node<State, E> for DetectRuntimeNode {
    type Outcome = DetectRuntimeOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, DetectRuntimeOutcome) {
        let Some(engine) = ENGINES.into_iter().find(|engine| env.is_installed(engine)) else {
            fail(
                &mut state,
                "Neither podman nor docker is installed. Install Podman Desktop or Docker Desktop and try again.",
            );
            return (state, DetectRuntimeOutcome::Unavailable);
        };
        if !env.is_running(engine) {
            let hint = if engine == "podman" {
                "start it with `podman machine start`"
            } else {
                "start Docker Desktop (or the Docker daemon)"
            };
            fail(
                &mut state,
                format!("{engine} is installed but not running: {hint} and try again."),
            );
            return (state, DetectRuntimeOutcome::Unavailable);
        }
        state.runtime = engine.to_string();
        (state, DetectRuntimeOutcome::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;

    fn detect(
        installed: Vec<&'static str>,
        running: Vec<&'static str>,
    ) -> (State, DetectRuntimeOutcome) {
        let mut env = ScriptedEnv {
            installed,
            running,
            ..ScriptedEnv::default()
        };
        DetectRuntimeNode.run(State::default(), &mut env)
    }

    #[test]
    fn prefers_podman() {
        let (state, outcome) = detect(vec!["docker", "podman"], vec!["docker", "podman"]);

        assert_eq!(outcome, DetectRuntimeOutcome::Ready);
        assert_eq!(state.runtime, "podman");
    }

    #[test]
    fn falls_back_to_docker() {
        let (state, outcome) = detect(vec!["docker"], vec!["docker"]);

        assert_eq!(outcome, DetectRuntimeOutcome::Ready);
        assert_eq!(state.runtime, "docker");
    }

    #[test]
    fn explains_how_to_install_an_engine() {
        let (state, outcome) = detect(vec![], vec![]);

        assert_eq!(outcome, DetectRuntimeOutcome::Unavailable);
        assert!(
            state
                .error
                .unwrap()
                .starts_with("Neither podman nor docker")
        );
    }

    #[test]
    fn explains_how_to_start_the_engine() {
        let (state, _) = detect(vec!["podman"], vec![]);
        assert!(state.error.unwrap().contains("podman machine start"));

        let (state, _) = detect(vec!["docker"], vec![]);
        assert!(state.error.unwrap().contains("Docker Desktop"));
    }
}
