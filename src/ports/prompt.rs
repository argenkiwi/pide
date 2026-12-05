use std::io;

/// Interactive input from the user.
pub trait Prompt {
    /// Shows `prompt` and reads one line without its line ending, or `None` at end of input.
    fn read_line(&mut self, prompt: &str) -> io::Result<Option<String>>;
}
