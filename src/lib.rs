//! `PiDE` (Pi Development Environment) as a library: the graph lives in [`graph`], the entry
//! point in `main.rs`. See `SPECS.md`.

mod env;
mod graph;
mod layout;
mod nodes;
mod pi_config;
pub mod ports;
mod server_url;
mod state;

pub use env::SystemEnv;
pub use graph::{Id, exit_code, pide_graph};
pub use state::State;
