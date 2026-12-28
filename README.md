# Hyperkey

Macht unter Linux eine Taste (Standard: Caps Lock) zum Hyperkey:

- **gedrückt halten** + Taste: Strg+Alt+Umschalt+Super + Taste
- **kurz antippen**: Escape

Arbeitet unterhalb des Desktops und sollte daher unter Wayland, X11 und in der
Textkonsole funktionieren.

## Bauen (Fedora)

    sudo dnf install cargo gtk4-devel libadwaita-devel
    cargo build --release

## Erst testen

Welche Geräte werden verwendet? Die eigene Tastatur muss mit `use` erscheinen:

    sudo ./target/release/hyperkey-daemon devices

Gibt die Tastatur nach 20 Sekunden garantiert wieder frei:

    sudo ./target/release/hyperkey-daemon run --timeout 20

**Notausstieg, jederzeit:** Strg links + Leertaste + Escape.

## Einrichten

    ./target/release/hyperkey

Taste wählen und auf „Einrichten“ klicken. Das installiert beide Programme nach
`/usr/local/bin`, den Dienst `hyperkey.service` und einen Eintrag im App-Menü.
„Entfernen“ macht das rückgängig, nur `/etc/hyperkey/config.toml` bleibt.

Nach dem Notausstieg läuft der Dienst erst nach einem Neustart oder nach
„Übernehmen“ wieder.

## Aufbau

- `crates/core`: Konfiguration und Tastenlogik, ohne Hardwarezugriff, mit Tests
- `crates/daemon`: liest `/dev/input`, schreibt über `/dev/uinput`, läuft als root
- `crates/ui`: GTK4/libadwaita-Oberfläche, läuft ohne root

## Fehlersuche

- `journalctl -u hyperkey`
- Tastatur schon beim Anmelden unbrauchbar: im GRUB-Menü an die Kernelzeile
  `systemd.mask=hyperkey.service` anhängen, dann „Entfernen“.
- `sudo hyperkey-daemon devices` zeigt, welche Geräte verwendet werden. Geräte
  mit Mausachsen werden übersprungen. Fehlt eine Tastatur, ihren exakten Namen
  (und den aller anderen gewünschten Tastaturen) in `/etc/hyperkey/config.toml`
  unter `devices = ["…"]` eintragen.

## Bekannte Grenzen

Hyperkey + Mausklick geht nicht: Die Zusatztasten werden erst mit der nächsten
Taste gesendet, damit GNOME beim bloßen Halten nicht die Übersicht öffnet.
