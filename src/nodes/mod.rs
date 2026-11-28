use std::error::Error as StdError;
use std::fmt::Debug;
use std::future::Future;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use tokio::runtime::Handle;

/// A processing step with async, fallible logic.
///
/// A node reads and mutates the shared state, then reports what happened as an
/// [`Outcome`](Node::Outcome). It never names the node that comes next: the graph in
/// [`crate::walks::pide`] wires outcomes to successors. [`Blocking`] adapts a node to
/// [`anda::Node`], which is synchronous.
pub trait Node<S> {
    /// What happened, one variant per outgoing edge.
    type Outcome: Copy + Eq + Hash + Debug + 'static;
    /// Why the node could not complete.
    type Error: StdError + Send + Sync + 'static;

    /// Runs the node against `state`.
    ///
    /// # Errors
    ///
    /// Returns [`Self::Error`](Node::Error) if the node fails; the graph halts.
    fn run(&self, state: &mut S)
    -> impl Future<Output = Result<Self::Outcome, Self::Error>> + Send;
}

/// What [`Blocking`] reports to the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flow<O> {
    /// The node ran and ended with this outcome.
    Ran(O),
    /// The node failed; the error is recorded in the state. Nothing is wired to this, so the
    /// graph halts.
    Errored,
}

/// The runtime a [`Blocking`] node drives its async body on; the graph's environment.
#[derive(Clone, Debug)]
pub struct Env {
    pub handle: Handle,
}

/// A state that can record a node's failure.
pub trait HasFatal {
    fn set_fatal(&mut self, error: Box<dyn StdError + Send + Sync>);
}

/// Adapts a [`Node`] to [`anda::Node`] by blocking on its async body.
///
/// The graph must run on a thread that is not driving the async runtime (see
/// [`crate::walks::pide::run`]).
#[derive(Clone, Debug, Default)]
pub struct Blocking<N>(pub N);

impl<N, S> anda::Node<S, Env> for Blocking<N>
where
    N: Node<S>,
    S: HasFatal + Send,
{
    type Outcome = Flow<N::Outcome>;

    fn run(&mut self, mut state: S, env: &mut Env) -> (S, Flow<N::Outcome>) {
        let flow = match env.handle.block_on(self.0.run(&mut state)) {
            Ok(outcome) => Flow::Ran(outcome),
            Err(error) => {
                state.set_fatal(Box::new(error));
                Flow::Errored
            }
        };
        (state, flow)
    }
}

pub mod build_image;
pub mod check_config;
pub mod detect_runtime;
pub mod ensure_containerfile;
pub mod ensure_prompt;
pub mod enter_host;
pub mod fail;
pub mod fetch_models;
pub mod finish;
pub mod launch;
pub mod resolve_target;
pub mod save_config;
pub mod select_model;

/// A state that targets a project folder.
pub trait HasTarget {
    fn target(&self) -> &Path;
    fn target_mut(&mut self) -> &mut PathBuf;
}

/// A state that knows which container engine (`podman` or `docker`) to drive.
pub trait HasRuntime {
    fn runtime(&self) -> &str;
    fn runtime_mut(&mut self) -> &mut String;
}

/// A state that knows the LLM server, both as the host sees it and as the container sees it.
pub trait HasServer {
    fn host_url(&self) -> &str;
    fn host_url_mut(&mut self) -> &mut String;
    fn container_url(&self) -> &str;
    fn container_url_mut(&mut self) -> &mut String;
}

/// A state that holds the models a server offers.
pub trait HasModels {
    fn models(&self) -> &[String];
    fn models_mut(&mut self) -> &mut Vec<String>;
}

/// A state that holds the selected model.
pub trait HasModel {
    fn model(&self) -> &str;
    fn model_mut(&mut self) -> &mut String;
}

/// A state that names a container image.
pub trait HasImage {
    fn image(&self) -> &str;
    fn image_mut(&mut self) -> &mut String;
}

/// A state that can record why the walk failed.
pub trait HasError {
    fn error(&self) -> Option<&str>;
    fn error_mut(&mut self) -> &mut Option<String>;
}
