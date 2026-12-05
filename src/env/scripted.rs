use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};

use crate::ports::{Console, Engine, Files, Host, LlmServer, Prompt};

/// The folder `resolve_dir` reports for any path, unless [`ScriptedEnv::resolved`] says otherwise.
pub const TARGET: &str = "/home/me/app";

/// Deterministic in-memory environment for tests: plays back what the user types and what the
/// server and engine answer, and records what was printed, written, built and run.
#[derive(Debug)]
pub struct ScriptedEnv {
    /// What `resolve_dir` returns; `None` means the folder does not exist.
    pub resolved: Option<PathBuf>,
    /// Lines the user types, in order; running out is end of input.
    pub lines: VecDeque<String>,
    /// Reading a line fails.
    pub fail_input: bool,
    pub files: BTreeMap<PathBuf, String>,
    /// Every file write fails.
    pub fail_writes: bool,
    /// Engines on `PATH`.
    pub installed: Vec<&'static str>,
    /// Engines that answer `info`.
    pub running: Vec<&'static str>,
    /// The engine command cannot be run for inspect, build or run.
    pub engine_broken: bool,
    /// The hash label on the existing image.
    pub label: Option<String>,
    pub build_ok: bool,
    /// The container's exit code.
    pub exit: Option<i32>,
    /// What each model-list request answers, in order.
    pub model_lists: VecDeque<Result<Vec<String>, String>>,
    pub git: BTreeMap<String, String>,
    pub terminal: bool,
    /// Prompts shown, in order.
    pub prompts: Vec<String>,
    /// URLs the model list was requested from, in order.
    pub fetched: Vec<String>,
    /// Labels of each build.
    pub builds: Vec<Vec<(String, String)>>,
    /// Arguments of each engine `run`.
    pub runs: Vec<Vec<String>>,
    pub printed: Vec<String>,
    pub eprinted: Vec<String>,
}

impl Default for ScriptedEnv {
    fn default() -> Self {
        Self {
            resolved: Some(PathBuf::from(TARGET)),
            lines: VecDeque::new(),
            fail_input: false,
            files: BTreeMap::new(),
            fail_writes: false,
            installed: vec!["podman"],
            running: vec!["podman"],
            engine_broken: false,
            label: None,
            build_ok: true,
            exit: Some(0),
            model_lists: VecDeque::new(),
            git: BTreeMap::new(),
            terminal: true,
            prompts: Vec::new(),
            fetched: Vec::new(),
            builds: Vec::new(),
            runs: Vec::new(),
            printed: Vec::new(),
            eprinted: Vec::new(),
        }
    }
}

impl ScriptedEnv {
    pub fn with_lines(mut self, lines: &[&str]) -> Self {
        self.lines = lines.iter().map(ToString::to_string).collect();
        self
    }

    /// Queues the answers to successive model-list requests.
    pub fn with_model_lists(mut self, lists: Vec<Result<&[&str], &str>>) -> Self {
        self.model_lists = lists
            .into_iter()
            .map(|list| {
                list.map(|ids| ids.iter().map(ToString::to_string).collect())
                    .map_err(str::to_string)
            })
            .collect();
        self
    }

    pub fn with_file(mut self, path: PathBuf, contents: &str) -> Self {
        self.files.insert(path, contents.to_string());
        self
    }

    pub fn file(&self, path: &Path) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }

    pub fn last_printed(&self) -> &str {
        self.printed.last().map_or("", String::as_str)
    }

    fn engine_result(&self) -> io::Result<()> {
        if self.engine_broken {
            Err(io::ErrorKind::NotFound.into())
        } else {
            Ok(())
        }
    }
}

impl Console for ScriptedEnv {
    fn write_line(&mut self, text: &str) {
        self.printed.push(text.into());
    }

    fn error_line(&mut self, text: &str) {
        self.eprinted.push(text.into());
    }
}

impl Prompt for ScriptedEnv {
    fn read_line(&mut self, prompt: &str) -> io::Result<Option<String>> {
        self.prompts.push(prompt.into());
        if self.fail_input {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(self.lines.pop_front())
    }
}

impl Files for ScriptedEnv {
    fn exists(&mut self, path: &Path) -> bool {
        self.files.contains_key(path)
    }

    fn read(&mut self, path: &Path) -> io::Result<String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn write(&mut self, path: &Path, contents: &str) -> io::Result<()> {
        if self.fail_writes {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.files.insert(path.to_path_buf(), contents.to_string());
        Ok(())
    }

    fn resolve_dir(&mut self, _path: &Path) -> Option<PathBuf> {
        self.resolved.clone()
    }
}

impl Engine for ScriptedEnv {
    fn is_installed(&mut self, engine: &str) -> bool {
        self.installed.contains(&engine)
    }

    fn is_running(&mut self, engine: &str) -> bool {
        self.running.contains(&engine)
    }

    fn image_label(&mut self, _: &str, _: &str, _: &str) -> io::Result<Option<String>> {
        self.engine_result()?;
        Ok(self.label.clone())
    }

    fn build(
        &mut self,
        _: &str,
        _: &str,
        _: &Path,
        _: &Path,
        labels: &[(&str, &str)],
    ) -> io::Result<bool> {
        self.engine_result()?;
        self.builds.push(
            labels
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        );
        Ok(self.build_ok)
    }

    fn run(&mut self, _: &str, args: &[String]) -> io::Result<Option<i32>> {
        self.engine_result()?;
        self.runs.push(args.to_vec());
        Ok(self.exit)
    }
}

impl LlmServer for ScriptedEnv {
    fn list_models(&mut self, base_url: &str) -> Result<Vec<String>, String> {
        self.fetched.push(base_url.into());
        self.model_lists
            .pop_front()
            .unwrap_or_else(|| Err("no scripted model list".into()))
    }
}

impl Host for ScriptedEnv {
    fn git_config(&mut self, key: &str) -> Option<String> {
        self.git.get(key).cloned()
    }

    fn is_terminal(&mut self) -> bool {
        self.terminal
    }
}
