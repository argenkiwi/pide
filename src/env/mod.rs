//! Environment implementations: the real world and a scripted test double.
//! Each implements every port, so one value serves as the graph's `E`.

mod container;
mod files;
mod git;
mod llm;
#[cfg(test)]
mod scripted;
mod system;
mod terminal;

#[cfg(test)]
pub use scripted::{ScriptedEnv, TARGET};
pub use system::SystemEnv;
