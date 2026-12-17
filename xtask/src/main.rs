use std::{env, ffi::OsString, path::PathBuf, process};

fn main() {
    let mut args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the repository")
        .to_owned();
    if args.first().is_some_and(|arg| arg == "--repository") {
        if args.len() < 2 {
            eprintln!("xtask: --repository requires a directory");
            process::exit(1);
        }
        root = PathBuf::from(args.remove(1));
        args.remove(0);
    }
    match xtask::execute(&root, &args) {
        Ok(code) => process::exit(code),
        Err(error) => {
            eprintln!("xtask: {error:#}");
            process::exit(1);
        }
    }
}
