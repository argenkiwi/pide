/// An OpenAI-compatible LLM server (Ollama, LM Studio and others).
pub trait LlmServer {
    /// The model ids served at `base_url` (a URL without `/v1`), sorted, or why that failed.
    fn list_models(&mut self, base_url: &str) -> Result<Vec<String>, String>;
}
