# Hyperkey

[![CI](https://github.com/rockschtar/hyperkey/actions/workflows/ci.yml/badge.svg)](https://github.com/rockschtar/hyperkey/actions/workflows/ci.yml)

Turns a key (Caps Lock by default) into a hyper key on Linux:

- **hold it** and press another key: Ctrl+Alt+Shift+Super + that key
- **tap it**: Escape

It works below the desktop. Tested on GNOME with Wayland, but it should also
work with X11, other desktops and the text console.

The app is available in English and German.

## Install

On Fedora, install it from
[COPR](https://copr.fedorainfracloud.org/coprs/rockschtar/hyperkey/) to get
updates together with the system:

    sudo dnf copr enable rockschtar/hyperkey
    sudo dnf install hyperkey

Or download the package from the
[latest release](https://github.com/rockschtar/hyperkey/releases/latest). There
are packages for x86-64, for Fedora 44 and later, and Ubuntu 24.04 or Debian 13
and later:

    sudo dnf install ./hyperkey-*.rpm
    sudo apt install ./hyperkey_*.deb

Then start **Hyperkey** from the app menu, choose a key and click **Enable**. Your keyboard is not changed before that.

**Emergency exit, at any time:** Left Ctrl + Space + Escape stops the service.
**Apply** in the app starts it again, and so does a reboot.

## Build the packages

Only needs Docker. The result is in `dist/`:

    packaging/build.sh rpm
    packaging/build.sh deb

To test installing and removing them in a clean container:

    packaging/test.sh rpm fedora:44
    packaging/test.sh deb ubuntu:24.04

## Develop

    sudo dnf install cargo gtk4-devel libadwaita-devel
    cargo test
    cargo build --release

To try the daemon without installing it, stop the service first if it is
running. This gives the keyboard back after 20 seconds:

    sudo ./target/release/hyperkey-daemon run --timeout 20

- `crates/core`: configuration and key logic, no hardware access, with tests
- `crates/daemon`: reads `/dev/input`, writes to `/dev/uinput`, runs as root
- `crates/ui`: GTK4/libadwaita app, runs without root
- `packaging`: service, menu entry, polkit policy and package builds
- `po`: translations

## Translate

Translations use gettext. To add a language, for example French:

    msginit --input=po/hyperkey.pot --locale=fr --output=po/fr.po
    echo fr >> po/LINGUAS

Fill in `po/fr.po`, for example with Poedit. To see the result, close the app
and run:

    po/compile.sh target
    LANGUAGE=fr cargo run -p hyperkey

After changing texts in the code, run `po/update.sh`.

## Release

Set the new version in `Cargo.toml`, run `cargo check` to update `Cargo.lock`,
and commit both. Then push a matching tag:

    git tag 0.2.0
    git push origin 0.2.0

GitHub Actions runs all checks, publishes the packages with checksums and starts
the COPR build, which uses `packaging/hyperkey.spec`. The
release notes come from the commit messages, which must follow
[Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/). To
verify where a downloaded package was built:

    gh attestation verify hyperkey-*.rpm --repo rockschtar/hyperkey

## Troubleshooting

- `journalctl -u hyperkey`
- Keyboard unusable at the login screen: in the GRUB menu, append
  `systemd.mask=hyperkey.service` to the kernel command line, then click
  **Disable** in the app.
- `sudo hyperkey-daemon devices` shows which devices are used. Devices with
  mouse axes are skipped. If a keyboard is missing, add its exact name, and the
  names of all other keyboards you want to use, to `devices = ["…"]` in
  `/etc/hyperkey/config.toml`.

## Known limits

Hyper key + mouse click does not work: the modifiers are only sent together with
the next key, so that GNOME does not open the overview when you just hold the key.

## License

GPL-3.0-or-later, see [LICENSE](LICENSE).
