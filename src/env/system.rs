use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};

use super::{container, files, git, llm, terminal};
use crate::ports::{Console, Engine, Files, Host, LlmServer, Prompt};

/// The real world: the terminal, the file system, the container engine, the LLM server and git.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemEnv;

impl Console for SystemEnv {
    fn write_line(&mut self, text: &str) {
        println!("{text}");
    }

    fn error_line(&mut self, text: &str) {
        eprintln!("{text}");
    }
}

impl Prompt for SystemEnv {
    fn read_line(&mut self, prompt: &str) -> io::Result<Option<String>> {
        terminal::prompt(prompt)
    }
}

impl Files for SystemEnv {
    fn exists(&mut self, path: &Path) -> bool {
        files::exists(path)
    }

    fn read(&mut self, path: &Path) -> io::Result<String> {
        files::read(path)
    }

    fn write(&mut self, path: &Path, contents: &str) -> io::Result<()> {
        files::write(path, contents)
    }

    fn resolve_dir(&mut self, path: &Path) -> Option<PathBuf> {
        files::resolve_dir(path)
    }
}

impl Engine for SystemEnv {
    fn is_installed(&mut self, engine: &str) -> bool {
        container::is_installed(engine)
    }

    fn is_running(&mut self, engine: &str) -> bool {
        container::is_running(engine)
    }

    fn image_label(&mut self, engine: &str, image: &str, key: &str) -> io::Result<Option<String>> {
        container::image_label(engine, image, key)
    }

    fn build(
        &mut self,
        engine: &str,
        image: &str,
        containerfile: &Path,
        context: &Path,
        labels: &[(&str, &str)],
    ) -> io::Result<bool> {
        container::build(engine, image, containerfile, context, labels)
    }

    fn run(&mut self, engine: &str, args: &[String]) -> io::Result<Option<i32>> {
        container::run(engine, args)
    }
}

impl LlmServer for SystemEnv {
    fn list_models(&mut self, base_url: &str) -> Result<Vec<String>, String> {
        llm::list_models(base_url)
    }
}

impl Host for SystemEnv {
    fn git_config(&mut self, key: &str) -> Option<String> {
        git::config(key)
    }

    fn is_terminal(&mut self) -> bool {
        io::stdin().is_terminal() && io::stdout().is_terminal()
    }
}
