//! `PiDE` (Pi Development Environment): sets up a containerised Pi coding agent for a project,
//! backed by a local LLM server, and launches it. Built as an `anda` graph. See `specs/pide.md`.

mod env;
mod layout;
mod nodes;
mod pi_config;
mod ports;
mod server_url;
mod state;

use std::process::ExitCode;

use anda::{Exit, Graph, Next, Routed};

use env::SystemEnv;
use nodes::{
    BuildImageNode, BuildImageOutcome, CheckConfigNode, CheckConfigOutcome, DetectRuntimeNode,
    DetectRuntimeOutcome, EnsureContainerfileNode, EnsureContainerfileOutcome, EnsurePromptNode,
    EnsurePromptOutcome, EnterHostNode, EnterHostOutcome, FailNode, FailOutcome, FetchModelsNode,
    FetchModelsOutcome, FinishNode, FinishOutcome, LaunchNode, LaunchOutcome, ResolveTargetNode,
    ResolveTargetOutcome, SaveConfigNode, SaveConfigOutcome, SelectModelsNode, SelectModelsOutcome,
};
use ports::{Console, Engine, Files, Host, LlmServer, Prompt};
use state::State;

/// Graph node positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    ResolveTarget,
    DetectRuntime,
    EnsureContainerfile,
    CheckConfig,
    EnterHost,
    FetchModels,
    SelectModels,
    SaveConfig,
    EnsurePrompt,
    BuildImage,
    Launch,
    Finish,
    Fail,
}

/// Builds a node together with the router that maps every outcome to `Next::To` or `Next::End`.
fn node<E>(id: Id) -> Routed<State, E, Id>
where
    E: Console + Engine + Files + Host + LlmServer + Prompt + 'static,
{
    match id {
        Id::ResolveTarget => Routed::new(ResolveTargetNode, |o| match o {
            ResolveTargetOutcome::Found => Next::To(Id::DetectRuntime),
            ResolveTargetOutcome::Invalid => Next::To(Id::Fail),
        }),
        Id::DetectRuntime => Routed::new(DetectRuntimeNode, |o| match o {
            DetectRuntimeOutcome::Ready => Next::To(Id::EnsureContainerfile),
            DetectRuntimeOutcome::Unavailable => Next::To(Id::Fail),
        }),
        Id::EnsureContainerfile => Routed::new(EnsureContainerfileNode, |o| match o {
            EnsureContainerfileOutcome::Ready => Next::To(Id::CheckConfig),
            EnsureContainerfileOutcome::Failed => Next::To(Id::Fail),
        }),
        Id::CheckConfig => Routed::new(CheckConfigNode, |o| match o {
            CheckConfigOutcome::HostKnown => Next::To(Id::FetchModels),
            CheckConfigOutcome::NeedsSetup => Next::To(Id::EnterHost),
        }),
        Id::EnterHost => Routed::new(EnterHostNode, |o| match o {
            EnterHostOutcome::Entered => Next::To(Id::FetchModels),
            EnterHostOutcome::Invalid => Next::To(Id::EnterHost),
            EnterHostOutcome::Cancelled => Next::To(Id::Fail),
        }),
        Id::FetchModels => Routed::new(FetchModelsNode, |o| match o {
            FetchModelsOutcome::Found => Next::To(Id::SelectModels),
            FetchModelsOutcome::Unreachable | FetchModelsOutcome::Empty => Next::To(Id::EnterHost),
        }),
        Id::SelectModels => Routed::new(SelectModelsNode, |o| match o {
            SelectModelsOutcome::Selected => Next::To(Id::SaveConfig),
            SelectModelsOutcome::Invalid => Next::To(Id::SelectModels),
            SelectModelsOutcome::Cancelled => Next::To(Id::Fail),
        }),
        Id::SaveConfig => Routed::new(SaveConfigNode, |o| match o {
            SaveConfigOutcome::Saved => Next::To(Id::EnsurePrompt),
            SaveConfigOutcome::Failed => Next::To(Id::Fail),
        }),
        Id::EnsurePrompt => Routed::new(EnsurePromptNode, |o| match o {
            EnsurePromptOutcome::Ready => Next::To(Id::BuildImage),
            EnsurePromptOutcome::Failed => Next::To(Id::Fail),
        }),
        Id::BuildImage => Routed::new(BuildImageNode, |o| match o {
            BuildImageOutcome::Ready => Next::To(Id::Launch),
            BuildImageOutcome::Failed => Next::To(Id::Fail),
        }),
        Id::Launch => Routed::new(LaunchNode, |o| match o {
            LaunchOutcome::Exited => Next::To(Id::Finish),
            LaunchOutcome::Failed => Next::To(Id::Fail),
        }),
        Id::Finish => Routed::new(FinishNode, |FinishOutcome::Done| Next::End),
        Id::Fail => Routed::new(FailNode, |FailOutcome::Done| Next::End),
    }
}

/// Declares the program: its entry node and the node factory.
fn pide_graph<E>() -> Graph<State, E, Id>
where
    E: Console + Engine + Files + Host + LlmServer + Prompt + 'static,
{
    Graph::new(Id::ResolveTarget, node)
}

/// Exit 1 only when the graph ended at `Fail`, which has already printed why.
fn exit_code(exit: &Exit<State, Id>) -> ExitCode {
    if exit.last_node == Id::Fail {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn main() -> ExitCode {
    let mut env = SystemEnv;
    let state = State::new(std::env::args().skip(1));
    let exit = pide_graph().run(state, &mut env);
    exit_code(&exit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use env::ScriptedEnv;
    use nodes::{BASE_CONTAINERFILE, GITIGNORE, PROMPT};
    use std::path::Path;

    fn run(args: &[&str], env: &mut ScriptedEnv) -> Exit<State, Id> {
        pide_graph().run(State::new(args.iter().copied()), env)
    }

    fn target() -> &'static Path {
        Path::new(env::TARGET)
    }

    fn models_of(env: &ScriptedEnv) -> pi_config::Saved {
        pi_config::parse(
            env.file(&layout::models_json(target())).unwrap(),
            env.file(&layout::settings_json(target())),
        )
        .unwrap()
    }

    /// A project pide has already set up, saved with `models` and `model` as the default.
    fn configured(url: &str, models: &[&str], model: &str) -> ScriptedEnv {
        let models: Vec<String> = models.iter().map(ToString::to_string).collect();
        ScriptedEnv {
            label: Some(layout::content_hash(BASE_CONTAINERFILE)),
            ..ScriptedEnv::default()
        }
        .with_file(layout::containerfile(target()), BASE_CONTAINERFILE)
        .with_file(layout::gitignore(target()), GITIGNORE)
        .with_file(
            layout::models_json(target()),
            &pi_config::render_models(url, &models),
        )
        .with_file(
            layout::settings_json(target()),
            &pi_config::render_settings(model),
        )
        .with_file(layout::containerfile_prompt(target()), "custom prompt")
    }

    #[test]
    fn sets_up_a_new_project_retrying_bad_input_then_launches() {
        let mut env = ScriptedEnv::default()
            .with_lines(&["ftp://nope", "", "localhost:1234", "9", "2,1"])
            .with_model_lists(vec![Err("connection refused"), Ok(&["llama3", "qwen3:8b"])]);

        let exit = run(&[], &mut env);

        assert_eq!(exit.last_node, Id::Finish);
        assert_eq!(exit_code(&exit), ExitCode::SUCCESS);
        let state = exit.state;
        assert_eq!(state.error, None);
        assert_eq!(state.runtime, "podman");
        assert_eq!(state.host_url.as_deref(), Some("http://localhost:1234"));
        assert_eq!(state.container_url, "http://host.docker.internal:1234");
        assert_eq!(state.selected, ["llama3", "qwen3:8b"]);
        assert_eq!(state.model, "llama3");
        assert_eq!(state.image, layout::image_name(target()));
        assert_eq!(
            env.fetched,
            ["http://localhost:11434", "http://localhost:1234"]
        );
        assert_eq!(
            env.file(&layout::containerfile(target())),
            Some(BASE_CONTAINERFILE)
        );
        assert_eq!(
            env.file(&layout::containerfile_prompt(target())),
            Some(PROMPT)
        );
        let saved = models_of(&env);
        assert_eq!(saved.base_url, "http://host.docker.internal:1234");
        assert_eq!(saved.models, ["llama3", "qwen3:8b"]);
        assert_eq!(saved.model.as_deref(), Some("llama3"));
        assert_eq!(env.builds.len(), 1);
        assert_eq!(env.runs.len(), 1);
        assert_eq!(
            env.last_printed(),
            "Changes made with /containerfile take effect the next time you run pide."
        );
    }

    #[test]
    fn a_configured_project_reviews_the_models_then_launches_without_a_rebuild() {
        let mut env = configured("http://host.docker.internal:11434", &["a", "b"], "b")
            .with_lines(&[""])
            .with_model_lists(vec![Ok(&["a", "b", "new"])]);

        let exit = run(&[], &mut env);

        assert_eq!(exit.last_node, Id::Finish);
        assert_eq!(env.fetched, ["http://localhost:11434"]);
        assert_eq!(exit.state.selected, ["a", "b"]);
        assert_eq!(exit.state.model, "b");
        assert!(env.builds.is_empty());
        assert_eq!(env.runs.len(), 1);
        assert_eq!(
            env.file(&layout::containerfile_prompt(target())),
            Some("custom prompt")
        );
    }

    #[test]
    fn a_changed_model_set_is_saved() {
        let mut env = configured("http://host.docker.internal:11434", &["a", "b"], "b")
            .with_lines(&["all"])
            .with_model_lists(vec![Ok(&["a", "c"])]);

        let exit = run(&[], &mut env);

        assert_eq!(exit.state.selected, ["a", "c"]);
        assert_eq!(exit.state.model, "a");
        assert_eq!(models_of(&env).models, ["a", "c"]);
    }

    #[test]
    fn the_host_parameter_overrides_the_saved_server_and_is_saved() {
        let mut env = configured("http://host.docker.internal:11434", &["a"], "a")
            .with_lines(&[""])
            .with_model_lists(vec![Ok(&["a"])]);

        let exit = run(&["--host", "gpu.lan:1234"], &mut env);

        assert_eq!(exit.last_node, Id::Finish);
        assert_eq!(env.fetched, ["http://gpu.lan:1234"]);
        assert_eq!(models_of(&env).base_url, "http://gpu.lan:1234");
    }

    #[test]
    fn an_unreachable_saved_server_falls_back_to_asking_for_one() {
        let mut env = configured("http://host.docker.internal:11434", &["a"], "a")
            .with_lines(&["localhost:1234", ""])
            .with_model_lists(vec![Err("connection refused"), Ok(&["a"])]);

        let exit = run(&[], &mut env);

        assert_eq!(exit.last_node, Id::Finish);
        assert_eq!(
            env.fetched,
            ["http://localhost:11434", "http://localhost:1234"]
        );
        assert_eq!(models_of(&env).base_url, "http://host.docker.internal:1234");
    }

    #[test]
    fn retries_the_host_when_the_server_has_no_models() {
        let mut env = ScriptedEnv::default()
            .with_lines(&["", "", "1"])
            .with_model_lists(vec![Ok(&[]), Ok(&["llama3"])]);

        let exit = run(&[], &mut env);

        assert_eq!(exit.state.error, None);
        assert_eq!(exit.state.model, "llama3");
    }

    #[test]
    fn a_malformed_host_fails_before_anything_is_written() {
        let mut env = ScriptedEnv::default();

        let exit = run(&["--host", "gpu:99999"], &mut env);

        assert_eq!(exit.last_node, Id::Fail);
        assert_eq!(exit_code(&exit), ExitCode::FAILURE);
        assert!(env.eprinted[0].starts_with("Error: \"gpu:99999\" is not a valid --host"));
        assert!(env.files.is_empty());
    }

    #[test]
    fn fails_if_the_target_is_missing() {
        let mut env = ScriptedEnv {
            resolved: None,
            ..ScriptedEnv::default()
        };

        let exit = run(&[], &mut env);

        assert_eq!(exit.last_node, Id::Fail);
        assert_eq!(
            env.eprinted,
            ["Error: The target folder . does not exist or is not a folder."]
        );
        assert!(env.runs.is_empty());
    }

    #[test]
    fn fails_without_a_container_engine() {
        let mut env = ScriptedEnv {
            installed: vec![],
            ..ScriptedEnv::default()
        };

        let exit = run(&[], &mut env);

        assert_eq!(exit.last_node, Id::Fail);
        assert!(env.eprinted[0].contains("Neither podman nor docker"));
    }

    #[test]
    fn fails_if_input_ends_during_setup() {
        let mut env = ScriptedEnv::default();

        let exit = run(&[], &mut env);

        assert_eq!(exit.last_node, Id::Fail);
        assert_eq!(
            exit.state.error.as_deref(),
            Some("No server URL was entered.")
        );
    }

    #[test]
    fn fails_if_input_ends_during_model_selection() {
        let mut env = ScriptedEnv::default()
            .with_lines(&[""])
            .with_model_lists(vec![Ok(&["llama3"])]);

        let exit = run(&[], &mut env);

        assert_eq!(exit.last_node, Id::Fail);
        assert_eq!(exit.state.error.as_deref(), Some("No model was selected."));
    }

    #[test]
    fn fails_if_the_build_fails() {
        let mut env = ScriptedEnv {
            label: None,
            build_ok: false,
            ..configured("http://host.docker.internal:11434", &["a"], "a")
        }
        .with_lines(&[""])
        .with_model_lists(vec![Ok(&["a"])]);

        let exit = run(&[], &mut env);

        assert_eq!(exit.last_node, Id::Fail);
        assert!(exit.state.error.unwrap().starts_with("Building the image"));
        assert!(env.runs.is_empty());
    }

    #[test]
    fn fails_if_the_container_cannot_start() {
        let mut env = ScriptedEnv {
            exit: Some(125),
            ..configured("http://host.docker.internal:11434", &["a"], "a")
        }
        .with_lines(&[""])
        .with_model_lists(vec![Ok(&["a"])]);

        let exit = run(&[], &mut env);

        assert_eq!(exit_code(&exit), ExitCode::FAILURE);
        assert_eq!(
            exit.state.error.as_deref(),
            Some("podman could not start the container (exit code 125).")
        );
    }
}
