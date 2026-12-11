use std::path::PathBuf;

use anda::Node;

use super::fail;
use crate::ports::Files;
use crate::server_url;
use crate::state::State;

const USAGE: &str = "Usage: pide [--host <host[:port]>] [target]";

/// Where [`ResolveTargetNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum ResolveTargetOutcome {
    /// The target is an existing folder; its absolute path is recorded.
    Found,
    /// The arguments are malformed or the folder does not exist; the error is recorded.
    Invalid,
}

/// Reads `--host` and the target folder from the arguments, validates the host, and makes the
/// target's path absolute. The current folder is the default target.
pub struct ResolveTargetNode;

impl<E: Files> Node<State, E> for ResolveTargetNode {
    type Outcome = ResolveTargetOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, ResolveTargetOutcome) {
        let (host, target) = match parse_args(&state.args) {
            Ok(parsed) => parsed,
            Err(message) => {
                fail(&mut state, message);
                return (state, ResolveTargetOutcome::Invalid);
            }
        };
        if let Some(host) = host {
            let Some(url) = server_url::parse_host_arg(&host) else {
                fail(
                    &mut state,
                    format!(
                        "\"{host}\" is not a valid --host value: give a host, optionally followed by :port with a port from 1 to 65535."
                    ),
                );
                return (state, ResolveTargetOutcome::Invalid);
            };
            state.host_url = Some(url);
        }
        let Some(path) = env.resolve_dir(&target) else {
            fail(
                &mut state,
                format!(
                    "The target folder {} does not exist or is not a folder.",
                    target.display()
                ),
            );
            return (state, ResolveTargetOutcome::Invalid);
        };
        state.target = path;
        (state, ResolveTargetOutcome::Found)
    }
}

/// Splits the arguments into the `--host` value and the target folder.
fn parse_args(args: &[String]) -> Result<(Option<String>, PathBuf), String> {
    let mut host = None;
    let mut target = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--host" {
            let value = args
                .next()
                .ok_or_else(|| format!("--host needs a value. {USAGE}"))?;
            host = Some(value.clone());
        } else if let Some(value) = arg.strip_prefix("--host=") {
            host = Some(value.to_string());
        } else if arg.starts_with('-') && arg != "-" {
            return Err(format!("Unknown option {arg}. {USAGE}"));
        } else if target.is_some() {
            return Err(format!("Unexpected argument {arg}. {USAGE}"));
        } else {
            target = Some(PathBuf::from(arg));
        }
    }
    Ok((host, target.unwrap_or_else(|| PathBuf::from("."))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::ScriptedEnv;
    use std::path::Path;

    fn resolve(args: &[&str], env: &mut ScriptedEnv) -> (State, ResolveTargetOutcome) {
        ResolveTargetNode.run(State::new(args.iter().copied()), env)
    }

    #[test]
    fn records_the_absolute_target_and_no_host_by_default() {
        let (state, outcome) = resolve(&[], &mut ScriptedEnv::default());

        assert_eq!(outcome, ResolveTargetOutcome::Found);
        assert_eq!(state.target, Path::new("/home/me/app"));
        assert_eq!(state.host_url, None);
    }

    #[test]
    fn reads_the_host_in_either_form_and_a_target() {
        for args in [
            &["--host", "gpu:1234", "app"][..],
            &["app", "--host=gpu:1234"][..],
        ] {
            let (state, outcome) = resolve(args, &mut ScriptedEnv::default());

            assert_eq!(outcome, ResolveTargetOutcome::Found, "{args:?}");
            assert_eq!(state.host_url.as_deref(), Some("http://gpu:1234"));
        }
    }

    #[test]
    fn defaults_the_host_port() {
        let (state, _) = resolve(&["--host", "localhost"], &mut ScriptedEnv::default());

        assert_eq!(state.host_url.as_deref(), Some("http://localhost:11434"));
    }

    #[test]
    fn rejects_a_malformed_host() {
        let (state, outcome) = resolve(&["--host", "gpu:0"], &mut ScriptedEnv::default());

        assert_eq!(outcome, ResolveTargetOutcome::Invalid);
        assert!(
            state
                .error
                .unwrap()
                .starts_with("\"gpu:0\" is not a valid --host")
        );
        assert_eq!(state.host_url, None);
    }

    #[test]
    fn rejects_bad_arguments() {
        for (args, start) in [
            (&["--host"][..], "--host needs a value."),
            (&["--verbose"][..], "Unknown option --verbose."),
            (&["a", "b"][..], "Unexpected argument b."),
        ] {
            let (state, outcome) = resolve(args, &mut ScriptedEnv::default());

            assert_eq!(outcome, ResolveTargetOutcome::Invalid);
            assert!(state.error.unwrap().starts_with(start), "{args:?}");
        }
    }

    #[test]
    fn fails_if_the_folder_does_not_exist() {
        let mut env = ScriptedEnv {
            resolved: None,
            ..ScriptedEnv::default()
        };

        let (state, outcome) = resolve(&["nope"], &mut env);

        assert_eq!(outcome, ResolveTargetOutcome::Invalid);
        assert_eq!(
            state.error.as_deref(),
            Some("The target folder nope does not exist or is not a folder.")
        );
    }
}
