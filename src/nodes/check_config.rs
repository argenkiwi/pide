use anda::Node;

use crate::ports::{Console, Files};
use crate::state::{Previous, State};
use crate::{layout, pi_config, server_url};

/// Where [`CheckConfigNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum CheckConfigOutcome {
    /// A server URL is known, from `--host` or the saved configuration.
    HostKnown,
    /// No server URL is known yet.
    NeedsSetup,
}

/// Recovers the previous run's server, models and default model from `.pide/pi/` as defaults for
/// this run. A `--host` value wins over the saved server. Missing, unreadable or incomplete files
/// leave the defaults empty.
pub struct CheckConfigNode;

impl<E: Console + Files> Node<State, E> for CheckConfigNode {
    type Outcome = CheckConfigOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, CheckConfigOutcome) {
        let settings = env.read(&layout::settings_json(&state.target)).ok();
        let saved = env
            .read(&layout::models_json(&state.target))
            .ok()
            .and_then(|models| pi_config::parse(&models, settings.as_deref()));
        if let Some(saved) = saved {
            state.previous = Previous {
                models: saved.models,
                model: saved.model,
            };
            if state.host_url.is_none() {
                state.host_url = Some(server_url::from_container(&saved.base_url));
            }
        }
        match &state.host_url {
            Some(url) => {
                env.write_line(&format!("Using the LLM server at {url}."));
                (state, CheckConfigOutcome::HostKnown)
            }
            None => {
                env.write_line("Pi isn't configured for this project yet. Let's set it up.");
                (state, CheckConfigOutcome::NeedsSetup)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;
    use std::path::{Path, PathBuf};

    fn target() -> &'static Path {
        Path::new("/p")
    }

    fn saved(env: ScriptedEnv) -> ScriptedEnv {
        env.with_file(
            layout::models_json(target()),
            &pi_config::render_models(
                "http://host.docker.internal:1234",
                &["a".into(), "b".into()],
            ),
        )
        .with_file(
            layout::settings_json(target()),
            &pi_config::render_settings("b"),
        )
    }

    fn check(host_url: Option<&str>, env: &mut ScriptedEnv) -> (State, CheckConfigOutcome) {
        let state = State {
            target: PathBuf::from("/p"),
            host_url: host_url.map(str::to_string),
            ..State::default()
        };
        CheckConfigNode.run(state, env)
    }

    #[test]
    fn recovers_the_saved_server_for_the_host_and_the_previous_choices() {
        let mut env = saved(ScriptedEnv::default());

        let (state, outcome) = check(None, &mut env);

        assert_eq!(outcome, CheckConfigOutcome::HostKnown);
        assert_eq!(state.host_url.as_deref(), Some("http://localhost:1234"));
        assert_eq!(
            state.previous,
            Previous {
                models: vec!["a".into(), "b".into()],
                model: Some("b".into()),
            }
        );
    }

    #[test]
    fn keeps_the_host_from_the_parameter() {
        let mut env = saved(ScriptedEnv::default());

        let (state, outcome) = check(Some("http://gpu:11434"), &mut env);

        assert_eq!(outcome, CheckConfigOutcome::HostKnown);
        assert_eq!(state.host_url.as_deref(), Some("http://gpu:11434"));
        assert_eq!(state.previous.models, ["a", "b"]);
    }

    #[test]
    fn needs_setup_without_a_saved_config_or_parameter() {
        let mut env = ScriptedEnv::default();

        let (state, outcome) = check(None, &mut env);

        assert_eq!(outcome, CheckConfigOutcome::NeedsSetup);
        assert_eq!(state.previous, Previous::default());
        assert_eq!(state.error, None);
    }

    #[test]
    fn a_parameter_is_enough_without_a_saved_config() {
        let mut env = ScriptedEnv::default();

        let (_, outcome) = check(Some("http://gpu:11434"), &mut env);

        assert_eq!(outcome, CheckConfigOutcome::HostKnown);
    }

    #[test]
    fn unreadable_config_is_not_an_error() {
        let mut env = ScriptedEnv::default().with_file(layout::models_json(target()), "garbage");

        let (state, outcome) = check(None, &mut env);

        assert_eq!(outcome, CheckConfigOutcome::NeedsSetup);
        assert_eq!(state.error, None);
    }
}
