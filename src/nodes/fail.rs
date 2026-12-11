use anda::Node;

use crate::ports::Console;
use crate::state::State;

/// Shown if the graph reaches [`FailNode`] without an error recorded.
const UNKNOWN_ERROR: &str = "pide stopped for an unknown reason.";

/// Where [`FailNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum FailOutcome {
    Done,
}

/// Prints the recorded error to standard error. Reaching it makes pide exit unsuccessfully.
pub struct FailNode;

impl<E: Console> Node<State, E> for FailNode {
    type Outcome = FailOutcome;

    fn run(&mut self, state: State, env: &mut E) -> (State, FailOutcome) {
        env.error_line(&format!(
            "Error: {}",
            state.error.as_deref().unwrap_or(UNKNOWN_ERROR)
        ));
        (state, FailOutcome::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;

    #[test]
    fn prints_the_recorded_error_to_stderr() {
        let mut env = ScriptedEnv::default();
        let state = State {
            error: Some("boom".into()),
            ..State::default()
        };

        FailNode.run(state, &mut env);

        assert_eq!(env.eprinted, ["Error: boom"]);
        assert!(env.printed.is_empty());
    }

    #[test]
    fn prints_a_fallback_without_an_error() {
        let mut env = ScriptedEnv::default();

        FailNode.run(State::default(), &mut env);

        assert_eq!(env.eprinted, [format!("Error: {UNKNOWN_ERROR}")]);
    }
}
