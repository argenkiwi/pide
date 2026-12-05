use std::io;
use std::path::Path;

/// A container engine's command-line tool (`podman` or `docker`). Errors mean the tool could not
/// be run at all.
pub trait Engine {
    /// Whether the `engine` command is installed.
    fn is_installed(&mut self, engine: &str) -> bool;
    /// Whether `engine` is running and answering.
    fn is_running(&mut self, engine: &str) -> bool;
    /// Label `key` of `image`, or `None` if the image or the label does not exist.
    fn image_label(&mut self, engine: &str, image: &str, key: &str) -> io::Result<Option<String>>;
    /// Builds `image` from `containerfile` in `context`, adding `labels` and showing the engine's
    /// output. Returns whether the build succeeded.
    fn build(
        &mut self,
        engine: &str,
        image: &str,
        containerfile: &Path,
        context: &Path,
        labels: &[(&str, &str)],
    ) -> io::Result<bool>;
    /// Runs `engine` with `args`, attached to the terminal, and waits for it. Returns the exit
    /// code, or `None` if it was killed by a signal.
    fn run(&mut self, engine: &str, args: &[String]) -> io::Result<Option<i32>>;
}
