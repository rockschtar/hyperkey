//! Changes the system service. Called as root, usually by the UI via pkexec.
use hyperkey_core::{config, Config};
use std::{fs, io::Read, os::unix::fs::PermissionsExt, path::Path, process::Command};

const SERVICE: &str = "hyperkey.service";

fn require_root() -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("this command needs root".into());
    }
    Ok(())
}

/// Replaces the file in one step, so that nobody reads half a configuration.
fn write_config(config: &Config) -> Result<(), String> {
    let temp = format!("{}.new", config::PATH);
    let inner = || {
        fs::create_dir_all(Path::new(config::PATH).parent().expect("absolute path"))?;
        fs::write(&temp, config.to_toml())?;
        fs::set_permissions(&temp, fs::Permissions::from_mode(0o644))?;
        fs::rename(&temp, config::PATH)
    };
    inner().map_err(|e| format!("cannot write {}: {e}", config::PATH))
}

fn systemctl(args: &[&str]) -> Result<(), String> {
    match Command::new("systemctl").args(args).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("systemctl {} failed: {status}", args.join(" "))),
        Err(e) => Err(format!("cannot run systemctl: {e}")),
    }
}

pub fn apply() -> Result<(), String> {
    require_root()?;
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    write_config(&Config::parse(&text)?)?;
    systemctl(&["enable", SERVICE])?;
    systemctl(&["restart", SERVICE])
}

pub fn disable() -> Result<(), String> {
    require_root()?;
    systemctl(&["disable", "--now", SERVICE])
}
