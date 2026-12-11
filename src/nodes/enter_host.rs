use anda::Node;

use super::fail;
use crate::ports::{Console, Prompt};
use crate::server_url;
use crate::state::State;

/// Used when the user just presses Enter: Ollama's default address.
pub const DEFAULT_URL: &str = "http://localhost:11434";

/// Where [`EnterHostNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum EnterHostOutcome {
    /// A valid URL was entered (or the default taken) and recorded.
    Entered,
    /// The input was not a valid http(s) URL.
    Invalid,
    /// Input ended without a URL, or could not be read; the error is recorded.
    Cancelled,
}

/// Asks for the URL of the LLM server.
pub struct EnterHostNode;

impl<E: Console + Prompt> Node<State, E> for EnterHostNode {
    type Outcome = EnterHostOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, EnterHostOutcome) {
        env.write_line(
            "Enter the URL of your LLM server, e.g. http://localhost:11434 (Ollama) or http://localhost:1234 (LM Studio).",
        );
        let input = match env.read_line(&format!("Server URL [{DEFAULT_URL}]: ")) {
            Ok(Some(input)) => input,
            Ok(None) => {
                fail(&mut state, "No server URL was entered.");
                return (state, EnterHostOutcome::Cancelled);
            }
            Err(e) => {
                fail(&mut state, format!("Could not read the server URL: {e}"));
                return (state, EnterHostOutcome::Cancelled);
            }
        };
        let input = match input.trim() {
            "" => DEFAULT_URL,
            input => input,
        };
        match server_url::normalise(input) {
            Some(url) => {
                state.host_url = Some(url);
                (state, EnterHostOutcome::Entered)
            }
            None => {
                env.write_line(&format!("Error: \"{input}\" is not a valid http(s) URL."));
                (state, EnterHostOutcome::Invalid)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;

    fn enter(env: &mut ScriptedEnv) -> (State, EnterHostOutcome) {
        EnterHostNode.run(State::default(), env)
    }

    #[test]
    fn records_a_normalised_url() {
        let mut env = ScriptedEnv::default().with_lines(&["localhost:1234/v1/"]);

        let (state, outcome) = enter(&mut env);

        assert_eq!(outcome, EnterHostOutcome::Entered);
        assert_eq!(state.host_url.as_deref(), Some("http://localhost:1234"));
    }

    #[test]
    fn uses_the_ollama_default_on_empty_input() {
        let mut env = ScriptedEnv::default().with_lines(&[""]);

        let (state, outcome) = enter(&mut env);

        assert_eq!(outcome, EnterHostOutcome::Entered);
        assert_eq!(state.host_url.as_deref(), Some(DEFAULT_URL));
    }

    #[test]
    fn rejects_a_malformed_url() {
        let mut env = ScriptedEnv::default().with_lines(&["ftp://nope"]);

        let (state, outcome) = enter(&mut env);

        assert_eq!(outcome, EnterHostOutcome::Invalid);
        assert_eq!(state.host_url, None);
        assert_eq!(
            env.last_printed(),
            "Error: \"ftp://nope\" is not a valid http(s) URL."
        );
    }

    #[test]
    fn cancels_at_end_of_input_or_on_a_read_error() {
        let (state, outcome) = enter(&mut ScriptedEnv::default());
        assert_eq!(outcome, EnterHostOutcome::Cancelled);
        assert_eq!(state.error.as_deref(), Some("No server URL was entered."));

        let (state, outcome) = enter(&mut ScriptedEnv {
            fail_input: true,
            ..ScriptedEnv::default()
        });
        assert_eq!(outcome, EnterHostOutcome::Cancelled);
        assert!(
            state
                .error
                .unwrap()
                .starts_with("Could not read the server URL")
        );
    }
}
