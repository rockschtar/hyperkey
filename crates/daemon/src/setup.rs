//! Installs the system service. Called as root, usually by the UI via pkexec.
use hyperkey_core::{config, Config};
use std::{
    fs,
    io::{ErrorKind, Read},
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
};

const DAEMON: &str = "/usr/local/bin/hyperkey-daemon";
const UI: &str = "/usr/local/bin/hyperkey";
const UNIT: &str = "/etc/systemd/system/hyperkey.service";
const DESKTOP: &str = "/usr/local/share/applications/io.github.hyperkey.desktop";

const UNIT_TEXT: &str = "[Unit]
Description=Hyperkey keyboard remapper

[Service]
ExecStart=/usr/local/bin/hyperkey-daemon run
Restart=on-failure
RestartSec=2
ProtectSystem=strict
ProtectHome=yes

[Install]
WantedBy=multi-user.target
";

const DESKTOP_TEXT: &str = "[Desktop Entry]
Type=Application
Name=Hyperkey
Comment=Hyperkey einrichten
Exec=/usr/local/bin/hyperkey
Icon=input-keyboard
Categories=Settings;HardwareSettings;
";

fn require_root() -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("this command needs root".into());
    }
    Ok(())
}

/// Writes next to the target and renames: safe while the old binary is running.
fn write(path: &str, data: &[u8], mode: u32) -> Result<(), String> {
    let temp = format!("{path}.new");
    let inner = || {
        fs::create_dir_all(Path::new(path).parent().expect("absolute path"))?;
        fs::write(&temp, data)?;
        fs::set_permissions(&temp, fs::Permissions::from_mode(mode))?;
        fs::rename(&temp, path)
    };
    inner().map_err(|e| format!("cannot write {path}: {e}"))
}

fn copy(from: &Path, to: &str) -> Result<(), String> {
    if from == Path::new(to) {
        return Ok(());
    }
    let data = fs::read(from).map_err(|e| format!("cannot read {}: {e}", from.display()))?;
    write(to, &data, 0o755)
}

fn systemctl(args: &[&str]) -> Result<(), String> {
    match Command::new("systemctl").args(args).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("systemctl {} failed: {status}", args.join(" "))),
        Err(e) => Err(format!("cannot run systemctl: {e}")),
    }
}

pub fn install() -> Result<(), String> {
    require_root()?;
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let config = Config::parse(&text)?;

    let daemon = std::env::current_exe().map_err(|e| e.to_string())?;
    copy(&daemon, DAEMON)?;
    let ui = daemon.with_file_name("hyperkey");
    if ui.exists() {
        copy(&ui, UI)?;
        write(DESKTOP, DESKTOP_TEXT.as_bytes(), 0o644)?;
    }
    write(config::PATH, config.to_toml().as_bytes(), 0o644)?;
    write(UNIT, UNIT_TEXT.as_bytes(), 0o644)?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", "hyperkey.service"])?;
    systemctl(&["restart", "hyperkey.service"])
}

pub fn uninstall() -> Result<(), String> {
    require_root()?;
    if Path::new(UNIT).exists() {
        systemctl(&["disable", "--now", "hyperkey.service"])?;
    }
    for path in [UNIT, DAEMON, UI, DESKTOP] {
        match fs::remove_file(path) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(format!("cannot remove {path}: {e}"))
            }
            _ => {}
        }
    }
    systemctl(&["daemon-reload"])
}
