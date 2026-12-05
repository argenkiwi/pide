//! Effect traits (ports). Nodes bound the graph environment `E` by the ports they use and call
//! through it, never touching the terminal, the file system, the container engine, the LLM
//! server or git directly.

mod console;
mod engine;
mod files;
mod host;
mod llm_server;
mod prompt;

pub use console::Console;
pub use engine::Engine;
pub use files::Files;
pub use host::Host;
pub use llm_server::LlmServer;
pub use prompt::Prompt;
