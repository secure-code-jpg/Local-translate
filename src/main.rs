#![forbid(unsafe_code)]

#[cfg(not(target_os = "linux"))]
compile_error!("plain translate requires Linux and Wayland.");

mod app;
mod desktop;
mod dictionary;
mod render;
mod languages;
mod translation;
mod ui;

use std::process::ExitCode;

pub const APP_ID: &str = "org.localtranslate.LocalTranslate";
const TITLE: &str = "plain translate";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|arg| arg == "--benchmark") {
        let offline = match (
            args.next().as_ref().and_then(|arg| arg.to_str()),
            args.next(),
        ) {
            (Some("cpu"), None) => false,
            (Some("offline"), None) => true,
            _ => {
                eprintln!("Usage: local-translate --benchmark cpu|offline");
                return ExitCode::FAILURE;
            }
        };
        return match translation::run_benchmark(offline) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Translation benchmark failed: {error}");
                ExitCode::FAILURE
            }
        };
    }

    match desktop::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{TITLE} could not open a Wayland software-rendered window: {error}");
            ExitCode::FAILURE
        }
    }
}
