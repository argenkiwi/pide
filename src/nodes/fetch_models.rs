use anda::Node;

use crate::ports::{Console, LlmServer};
use crate::state::State;

/// Where [`FetchModelsNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum FetchModelsOutcome {
    /// The server offers models; they are recorded.
    Found,
    /// The server could not be reached or answered with an error.
    Unreachable,
    /// The server answered but offers no models.
    Empty,
}

/// Asks the LLM server which models it offers right now.
pub struct FetchModelsNode;

impl<E: Console + LlmServer> Node<State, E> for FetchModelsNode {
    type Outcome = FetchModelsOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, FetchModelsOutcome) {
        let url = state.host_url().to_string();
        env.write_line(&format!("Fetching models from {url}..."));
        match env.list_models(&url) {
            Err(e) => {
                env.write_line(&format!(
                    "Error: could not get the model list from {url}: {e}"
                ));
                (state, FetchModelsOutcome::Unreachable)
            }
            Ok(models) if models.is_empty() => {
                env.write_line(&format!(
                    "The server at {url} has no models. Pull one (e.g. `ollama pull qwen3`) or load one in LM Studio, then try again."
                ));
                (state, FetchModelsOutcome::Empty)
            }
            Ok(models) => {
                state.models = models;
                (state, FetchModelsOutcome::Found)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;

    fn fetch(env: &mut ScriptedEnv) -> (State, FetchModelsOutcome) {
        let state = State {
            host_url: Some("http://h:1".into()),
            ..State::default()
        };
        FetchModelsNode.run(state, env)
    }

    #[test]
    fn records_the_models_from_the_host_url() {
        let mut env = ScriptedEnv::default().with_model_lists(vec![Ok(&["a", "b"])]);

        let (state, outcome) = fetch(&mut env);

        assert_eq!(outcome, FetchModelsOutcome::Found);
        assert_eq!(state.models, ["a", "b"]);
        assert_eq!(env.fetched, ["http://h:1"]);
    }

    #[test]
    fn names_the_url_when_the_server_is_unreachable() {
        let mut env = ScriptedEnv::default().with_model_lists(vec![Err("connection refused")]);

        let (_, outcome) = fetch(&mut env);

        assert_eq!(outcome, FetchModelsOutcome::Unreachable);
        assert_eq!(
            env.last_printed(),
            "Error: could not get the model list from http://h:1: connection refused"
        );
    }

    #[test]
    fn suggests_pulling_a_model_when_there_are_none() {
        let mut env = ScriptedEnv::default().with_model_lists(vec![Ok(&[])]);

        let (state, outcome) = fetch(&mut env);

        assert_eq!(outcome, FetchModelsOutcome::Empty);
        assert!(state.models.is_empty());
        assert!(env.last_printed().contains("ollama pull"));
    }
}
