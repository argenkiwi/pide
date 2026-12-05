use std::io;
use std::path::{Path, PathBuf};

/// The host file system.
pub trait Files {
    fn exists(&mut self, path: &Path) -> bool;
    /// Reads `path` as UTF-8 text.
    fn read(&mut self, path: &Path) -> io::Result<String>;
    /// Writes `contents` to `path`, creating its parent folders first.
    fn write(&mut self, path: &Path, contents: &str) -> io::Result<()>;
    /// The absolute path of `path` if it is an existing folder.
    fn resolve_dir(&mut self, path: &Path) -> Option<PathBuf>;
}
