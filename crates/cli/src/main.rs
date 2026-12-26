//! The `adv` binary: parses the arguments and runs the library dispatcher on the real
//! terminal streams.
#![forbid(unsafe_code)]

use std::process::ExitCode;

/// The command line has many subcommands; building it in a debug build needs more than the 1 MiB
/// that Windows gives the main thread (the 0.1.138 CI run overflowed it, even for `--version`).
const STACK_BYTES: usize = 32 * 1024 * 1024;

fn main() -> ExitCode {
    match std::thread::Builder::new()
        .name("adv".into())
        .stack_size(STACK_BYTES)
        .spawn(real_main)
    {
        Ok(worker) => worker.join().unwrap_or(ExitCode::from(101)),
        Err(e) => {
            eprintln!("error: cannot start the worker thread: {e}");
            ExitCode::from(1)
        }
    }
}

fn real_main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        println!(
            "Allods Data Viewer {} (core {})",
            env!("CARGO_PKG_VERSION"),
            adv_cli::core_version()
        );
        return ExitCode::SUCCESS;
    }
    // A closed pipe (`adv ... | head`) is not an error worth a backtrace.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = info.to_string();
        if text.contains("Broken pipe") {
            std::process::exit(0);
        }
        default_hook(info);
    }));
    let mut out = std::io::stdout();
    let mut err = std::io::stderr();
    match adv_cli::run_args(std::mem::take(&mut args), &mut out, &mut err) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(1)
        }
    }
}
