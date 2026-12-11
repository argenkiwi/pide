use anda::Node;

use crate::ports::Console;
use crate::state::State;

/// Where [`FinishNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum FinishOutcome {
    Done,
}

/// Sums up the session after Pi exits: the project, the server and the models made available
/// (marking the default), with a reminder about `/containerfile`.
pub struct FinishNode;

impl<E: Console> Node<State, E> for FinishNode {
    type Outcome = FinishOutcome;

    fn run(&mut self, state: State, env: &mut E) -> (State, FinishOutcome) {
        env.write_line(&format!(
            "Pi has exited. Project: {}",
            state.target.display()
        ));
        env.write_line(&format!("Server: {}", state.host_url()));
        env.write_line("Models:");
        for model in &state.selected {
            let mark = if *model == state.model {
                " (default)"
            } else {
                ""
            };
            env.write_line(&format!("  {model}{mark}"));
        }
        env.write_line("Changes made with /containerfile take effect the next time you run pide.");
        (state, FinishOutcome::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;
    use std::path::PathBuf;

    #[test]
    fn lists_the_project_server_and_models_marking_the_default() {
        let mut env = ScriptedEnv::default();
        let state = State {
            target: PathBuf::from("/p"),
            host_url: Some("http://localhost:11434".into()),
            selected: vec!["a".into(), "b".into()],
            model: "b".into(),
            ..State::default()
        };

        let (_, outcome) = FinishNode.run(state, &mut env);

        assert_eq!(outcome, FinishOutcome::Done);
        assert_eq!(
            env.printed,
            [
                "Pi has exited. Project: /p",
                "Server: http://localhost:11434",
                "Models:",
                "  a",
                "  b (default)",
                "Changes made with /containerfile take effect the next time you run pide.",
            ]
        );
    }
}
