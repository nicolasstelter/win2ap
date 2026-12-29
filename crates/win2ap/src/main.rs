//! Tray mode is a GUI process (no console). CLI subcommands attach to a parent console when present.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod tray;
mod ui;
mod win32;

use tracing_subscriber::EnvFilter;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        win32::console::attach_parent();
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env().add_directive("win2ap=info".parse().unwrap()),
        )
        .init();

    if args.is_empty() {
        win32::app_id::set_app_user_model_id();
        if !win32::single_instance::try_acquire() {
            win32::single_instance::notify_already_running();
            return;
        }
        if let Err(e) = tray::run_tray() {
            win32::dialog::error("win2ap", &format!("{e:#}"));
            std::process::exit(1);
        }
        return;
    }

    let code = cli::run(&args);
    std::process::exit(code);
}
