use anda::Node;

use super::write_or_fail;
use crate::ports::{Console, Files};
use crate::state::State;
use crate::{layout, pi_config, server_url};

/// Where [`SaveConfigNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum SaveConfigOutcome {
    /// Pi's configuration was written.
    Saved,
    /// A file could not be written; the error is recorded.
    Failed,
}

/// Writes Pi's `models.json` (one provider, every selected model) and `settings.json` (the
/// default model) on every run, so the saved state matches the session about to start.
pub struct SaveConfigNode;

impl<E: Console + Files> Node<State, E> for SaveConfigNode {
    type Outcome = SaveConfigOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, SaveConfigOutcome) {
        let container_url = server_url::for_container(state.host_url());
        let target = state.target.clone();
        let models = pi_config::render_models(&container_url, &state.selected);
        let settings = pi_config::render_settings(&state.model);
        if !write_or_fail(env, &mut state, &layout::models_json(&target), &models)
            || !write_or_fail(env, &mut state, &layout::settings_json(&target), &settings)
        {
            return (state, SaveConfigOutcome::Failed);
        }
        env.write_line(&format!(
            "Saved Pi's configuration to {}.",
            layout::pi_dir(&target).display()
        ));
        state.container_url = container_url;
        (state, SaveConfigOutcome::Saved)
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
            host_url: Some("http://localhost:1234".into()),
            selected: vec!["a".into(), "b".into()],
            model: "b".into(),
            ..State::default()
        }
    }

    #[test]
    fn writes_every_selected_model_for_the_container_and_the_default() {
        let mut env = ScriptedEnv::default();

        let (state, outcome) = SaveConfigNode.run(state(), &mut env);

        assert_eq!(outcome, SaveConfigOutcome::Saved);
        assert_eq!(state.container_url, "http://host.docker.internal:1234");
        let saved = pi_config::parse(
            env.file(Path::new("/p/.pide/pi/models.json")).unwrap(),
            env.file(Path::new("/p/.pide/pi/settings.json")),
        )
        .unwrap();
        assert_eq!(saved.base_url, "http://host.docker.internal:1234");
        assert_eq!(saved.models, ["a", "b"]);
        assert_eq!(saved.model.as_deref(), Some("b"));
    }

    #[test]
    fn records_a_write_failure() {
        let mut env = ScriptedEnv {
            fail_writes: true,
            ..ScriptedEnv::default()
        };

        let (state, outcome) = SaveConfigNode.run(state(), &mut env);

        assert_eq!(outcome, SaveConfigOutcome::Failed);
        assert!(state.error.unwrap().contains("models.json"));
    }
}
