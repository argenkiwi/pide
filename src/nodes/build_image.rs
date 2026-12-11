use anda::Node;

use super::fail;
use crate::layout;
use crate::ports::{Console, Engine, Files};
use crate::state::State;

/// Where [`BuildImageNode`] leaves the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, anda::Outcome)]
pub enum BuildImageOutcome {
    /// The image matches the Containerfile, either already or after a build.
    Ready,
    /// The Containerfile could not be read, the engine could not be run or the build failed; the
    /// error is recorded.
    Failed,
}

/// Builds the project's image unless one built from the current Containerfile already exists.
pub struct BuildImageNode;

impl<E: Console + Engine + Files> Node<State, E> for BuildImageNode {
    type Outcome = BuildImageOutcome;

    fn run(&mut self, mut state: State, env: &mut E) -> (State, BuildImageOutcome) {
        let containerfile = layout::containerfile(&state.target);
        let contents = match env.read(&containerfile) {
            Ok(contents) => contents,
            Err(e) => {
                fail(
                    &mut state,
                    format!("Could not read {}: {e}", containerfile.display()),
                );
                return (state, BuildImageOutcome::Failed);
            }
        };
        let hash = layout::content_hash(&contents);
        let image = layout::image_name(&state.target);
        let engine = state.runtime.clone();
        state.image.clone_from(&image);

        match env.image_label(&engine, &image, layout::HASH_LABEL) {
            Ok(label) if label.as_deref() == Some(hash.as_str()) => {
                env.write_line(&format!("Image {image} is up to date."));
                return (state, BuildImageOutcome::Ready);
            }
            Ok(_) => {}
            Err(e) => {
                fail(&mut state, format!("Could not run {engine}: {e}"));
                return (state, BuildImageOutcome::Failed);
            }
        }

        env.write_line(&format!("Building image {image}..."));
        let context = layout::pide_dir(&state.target);
        match env.build(
            &engine,
            &image,
            &containerfile,
            &context,
            &[(layout::HASH_LABEL, &hash)],
        ) {
            Ok(true) => (state, BuildImageOutcome::Ready),
            Ok(false) => {
                fail(
                    &mut state,
                    format!(
                        "Building the image from {} failed. Fix the Containerfile and run pide again.",
                        containerfile.display()
                    ),
                );
                (state, BuildImageOutcome::Failed)
            }
            Err(e) => {
                fail(&mut state, format!("Could not run {engine}: {e}"));
                (state, BuildImageOutcome::Failed)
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

    fn env() -> ScriptedEnv {
        ScriptedEnv::default().with_file(layout::containerfile(target()), "FROM x")
    }

    fn build(env: &mut ScriptedEnv) -> (State, BuildImageOutcome) {
        let state = State {
            target: PathBuf::from("/p"),
            runtime: "podman".into(),
            ..State::default()
        };
        BuildImageNode.run(state, env)
    }

    #[test]
    fn builds_and_labels_the_image_with_the_containerfile_hash() {
        let mut env = env();

        let (state, outcome) = build(&mut env);

        assert_eq!(outcome, BuildImageOutcome::Ready);
        assert_eq!(state.image, layout::image_name(target()));
        assert_eq!(
            env.builds,
            [vec![(
                layout::HASH_LABEL.to_string(),
                layout::content_hash("FROM x")
            )]]
        );
    }

    #[test]
    fn skips_the_build_when_the_hash_matches() {
        let mut env = ScriptedEnv {
            label: Some(layout::content_hash("FROM x")),
            ..env()
        };

        let (_, outcome) = build(&mut env);

        assert_eq!(outcome, BuildImageOutcome::Ready);
        assert!(env.builds.is_empty());
    }

    #[test]
    fn records_a_failed_build() {
        let mut env = ScriptedEnv {
            build_ok: false,
            ..env()
        };

        let (state, outcome) = build(&mut env);

        assert_eq!(outcome, BuildImageOutcome::Failed);
        assert!(state.error.unwrap().starts_with("Building the image"));
    }

    #[test]
    fn records_an_engine_that_cannot_run_or_a_missing_containerfile() {
        let mut env = ScriptedEnv {
            engine_broken: true,
            ..env()
        };
        let (state, outcome) = build(&mut env);
        assert_eq!(outcome, BuildImageOutcome::Failed);
        assert!(state.error.unwrap().starts_with("Could not run podman"));

        let (state, outcome) = build(&mut ScriptedEnv::default());
        assert_eq!(outcome, BuildImageOutcome::Failed);
        assert!(state.error.unwrap().starts_with("Could not read"));
    }
}
