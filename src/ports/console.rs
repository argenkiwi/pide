/// Standard output and error.
pub trait Console {
    fn write_line(&mut self, text: &str);
    fn error_line(&mut self, text: &str);
}
