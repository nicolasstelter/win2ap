mod cli;
mod tray;
mod ui;
mod win32;

use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("win2ap=info".parse().unwrap()))
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        if !win32::single_instance::try_acquire() {
            win32::single_instance::notify_already_running();
            return;
        }
        if let Err(e) = tray::run_tray() {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        return;
    }

    let code = cli::run(&args);
    std::process::exit(code);
}