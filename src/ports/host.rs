/// Facts about the machine pide runs on.
pub trait Host {
    /// Host git config `key` (e.g. `user.name`), or `None` if it is unset.
    fn git_config(&mut self, key: &str) -> Option<String>;
    /// Whether both stdin and stdout are a terminal.
    fn is_terminal(&mut self) -> bool;
}
