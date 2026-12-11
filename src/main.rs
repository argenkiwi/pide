//! Entry point: builds the environment and runs the graph.

use std::process::ExitCode;

use pide::{State, SystemEnv, exit_code, pide_graph};

fn main() -> ExitCode {
    let mut env = SystemEnv;
    let state = State::new(std::env::args().skip(1));
    let exit = pide_graph().run(state, &mut env);
    exit_code(&exit)
}
