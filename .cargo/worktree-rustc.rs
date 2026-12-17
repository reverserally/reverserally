//! Transparent compiler wrapper. Its checkout-local path gives Cargo's workspace
//! artifacts distinct filename hashes while dependency artifacts remain shared.
use std::{
    env,
    process::{self, Command},
};

fn main() {
    let mut args = env::args_os().skip(1);
    let Some(compiler) = args.next() else {
        eprintln!("worktree-rustc: missing compiler executable");
        process::exit(1);
    };
    match Command::new(compiler).args(args).status() {
        Ok(status) => process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("worktree-rustc: {error}");
            process::exit(1);
        }
    }
}
