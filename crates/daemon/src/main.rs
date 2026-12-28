mod input;
mod setup;

use hyperkey_core::{config, Config};
use std::process::ExitCode;

const USAGE: &str = "Usage:
  hyperkey-daemon run [--timeout SECONDS] [--config FILE]
      Remap keys in the foreground. --timeout always gives the keyboard back
      after that time. Ctrl+Space+Escape quits at any moment.
  hyperkey-daemon devices
      List input devices and show which ones would be used.
  hyperkey-daemon apply
      Read a configuration from stdin, save it, enable and restart the service.
  hyperkey-daemon disable
      Stop the service and do not start it at boot. The configuration is kept.";

fn load(path: Option<&str>) -> Result<Config, String> {
    match std::fs::read_to_string(path.unwrap_or(config::PATH)) {
        Ok(text) => Config::parse(&text),
        Err(e) if path.is_none() && e.kind() == std::io::ErrorKind::NotFound => {
            Ok(Config::default())
        }
        Err(e) => Err(format!("cannot read the configuration: {e}")),
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let mut args = args.iter().map(String::as_str);
    let command = args.next().unwrap_or("");
    let (mut timeout, mut path) = (None, None);
    while let Some(arg) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match (command, arg) {
            ("run", "--timeout") => {
                timeout = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| "--timeout needs whole seconds")?,
                )
            }
            ("run", "--config") => path = Some(value),
            _ => return Err(USAGE.into()),
        }
    }
    match command {
        "run" => input::run(&load(path)?, timeout),
        "devices" => {
            input::list(&load(None)?);
            Ok(())
        }
        "apply" => setup::apply(),
        "disable" => setup::disable(),
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
