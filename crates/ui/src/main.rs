use adw::prelude::*;
use gettextrs::{
    bind_textdomain_codeset, bindtextdomain, gettext, setlocale, textdomain, LocaleCategory,
};
use gtk::{gio, glib};
use hyperkey_core::{config, keys, Config};
use std::{ffi::OsStr, path::PathBuf, rc::Rc, time::Duration};

const DOMAIN: &str = "hyperkey";

type Table = &'static [(&'static str, u16, &'static str)];

struct Ui {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    status: adw::ActionRow,
    trigger: adw::ComboRow,
    tap: adw::ComboRow,
    timeout: adw::SpinRow,
    modifiers: Vec<adw::SwitchRow>,
    apply: gtk::Button,
    remove: gtk::Button,
    /// Device names are not editable here, only preserved.
    devices: Vec<String>,
}

fn combo(title: &str, table: Table, selected: &str) -> adw::ComboRow {
    let labels: Vec<String> = table.iter().map(|k| gettext(k.2)).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let index = table.iter().position(|k| k.0 == selected).unwrap_or(0);
    adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(&labels))
        .selected(index as u32)
        .build()
}

fn chosen(row: &adw::ComboRow, table: Table) -> String {
    table[row.selected() as usize].0.to_string()
}

/// The freshly built daemon next to this program, otherwise the installed one.
fn daemon_path() -> Option<PathBuf> {
    let sibling = std::env::current_exe()
        .ok()?
        .with_file_name("hyperkey-daemon");
    [sibling, PathBuf::from("/usr/bin/hyperkey-daemon")]
        .into_iter()
        .find(|p| p.exists())
}

impl Ui {
    fn new(app: &adw::Application) -> Rc<Self> {
        let (config, problem) = match std::fs::read_to_string(config::PATH) {
            Ok(text) => match Config::parse(&text) {
                Ok(config) => (config, None),
                Err(e) => (Config::default(), Some(e)),
            },
            Err(_) => (Config::default(), None),
        };

        let status = adw::ActionRow::builder()
            .title(gettext("Background service"))
            .build();
        let status_group = adw::PreferencesGroup::new();
        status_group.add(&status);

        let trigger = combo(&gettext("Hyper key"), keys::TRIGGERS, &config.trigger);
        let tap = combo(&gettext("Tapping it sends"), keys::TAPS, &config.tap);
        let timeout = adw::SpinRow::with_range(50.0, 1000.0, 10.0);
        timeout.set_title(&gettext("Longest tap (ms)"));
        timeout.set_subtitle(&gettext("Pressing it longer does not count as a tap"));
        timeout.set_value(config.tap_timeout_ms as f64);
        let key_group = adw::PreferencesGroup::builder()
            .title(gettext("Key"))
            .build();
        key_group.add(&trigger);
        key_group.add(&tap);
        key_group.add(&timeout);

        let mod_group = adw::PreferencesGroup::builder()
            .title(gettext("Holding it sends"))
            .build();
        let modifiers: Vec<_> = keys::MODIFIERS
            .iter()
            .map(|m| {
                let active = config.modifiers.iter().any(|c| c == m.0);
                let row = adw::SwitchRow::builder()
                    .title(gettext(m.2))
                    .active(active)
                    .build();
                mod_group.add(&row);
                row
            })
            .collect();

        let page = adw::PreferencesPage::new();
        page.add(&status_group);
        page.add(&key_group);
        page.add(&mod_group);

        let apply = gtk::Button::with_label(&gettext("Apply"));
        apply.add_css_class("suggested-action");
        let remove = gtk::Button::with_label(&gettext("Disable"));
        let header = adw::HeaderBar::new();
        header.pack_start(&remove);
        header.pack_end(&apply);

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&page));
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&toasts));
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Hyperkey")
            .default_width(480)
            .default_height(680)
            .content(&view)
            .build();

        let ui = Rc::new(Self {
            window,
            toasts,
            status,
            trigger,
            tap,
            timeout,
            modifiers,
            apply,
            remove,
            devices: config.devices,
        });
        if let Some(problem) = problem {
            ui.toast(
                &gettext("Invalid configuration, showing defaults: {error}")
                    .replace("{error}", &problem),
            );
        }
        ui
    }

    fn config(&self) -> Config {
        Config {
            trigger: chosen(&self.trigger, keys::TRIGGERS),
            tap: chosen(&self.tap, keys::TAPS),
            tap_timeout_ms: self.timeout.value() as u64,
            modifiers: keys::MODIFIERS
                .iter()
                .zip(&self.modifiers)
                .filter(|(_, row)| row.is_active())
                .map(|(m, _)| m.0.to_string())
                .collect(),
            devices: self.devices.clone(),
        }
    }

    fn toast(&self, text: &str) {
        // Titles are Pango markup by default; error messages are not.
        self.toasts
            .add_toast(adw::Toast::builder().title(text).use_markup(false).build());
    }

    /// Runs the daemon's setup command as root; polkit asks for the password.
    async fn setup(&self, command: &str, stdin: Option<String>, done: &str) {
        let Some(daemon) = daemon_path() else {
            self.toast(&gettext("hyperkey-daemon was not found"));
            return;
        };
        self.apply.set_sensitive(false);
        self.remove.set_sensitive(false);
        let argv = [
            OsStr::new("pkexec"),
            daemon.as_os_str(),
            OsStr::new(command),
        ];
        let flags = gio::SubprocessFlags::STDIN_PIPE
            | gio::SubprocessFlags::STDOUT_SILENCE
            | gio::SubprocessFlags::STDERR_PIPE;
        let message = match gio::Subprocess::newv(&argv, flags) {
            Err(e) => e.to_string(),
            Ok(process) => match process.communicate_utf8_future(stdin).await {
                Err(e) => e.to_string(),
                Ok(_) if process.is_successful() => done.to_string(),
                Ok(_) if process.has_exited() && process.exit_status() == 126 => {
                    gettext("Cancelled")
                }
                Ok((_, stderr)) => {
                    gettext("Failed: {error}").replace("{error}", stderr.unwrap_or_default().trim())
                }
            },
        };
        self.toast(&message);
        self.apply.set_sensitive(true);
        self.refresh().await;
    }

    async fn refresh(&self) {
        let active = systemctl("is-active").await;
        let enabled = systemctl("is-enabled").await;
        let installed = !enabled.is_empty() && enabled != "not-found";
        let on = active == "active" || enabled == "enabled";
        self.status.set_subtitle(&match active.as_str() {
            "active" => gettext("Active"),
            "failed" => gettext("Error, for details run: journalctl -u hyperkey"),
            "activating" => gettext("Starting…"),
            _ if !installed => gettext("Service not installed"),
            _ if on => gettext("Stopped, starts at the next boot"),
            _ => gettext("Off"),
        });
        // While a setup command runs, both buttons stay disabled.
        if self.apply.is_sensitive() {
            self.apply.set_label(&if on {
                gettext("Apply")
            } else {
                gettext("Enable")
            });
            self.remove.set_sensitive(on);
        }
    }
}

/// Asks for the state of the service, which needs no privileges.
async fn systemctl(query: &str) -> String {
    let argv = ["systemctl", query, "hyperkey.service"].map(OsStr::new);
    let flags = gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE;
    let Ok(process) = gio::Subprocess::newv(&argv, flags) else {
        return String::new();
    };
    match process.communicate_utf8_future(None).await {
        Ok((Some(out), _)) => out.trim().to_string(),
        _ => String::new(),
    }
}

fn activate(app: &adw::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    let ui = Ui::new(app);

    let this = ui.clone();
    ui.apply.connect_clicked(move |_| {
        let ui = this.clone();
        glib::spawn_future_local(async move {
            let config = ui.config();
            if config.modifiers.is_empty() {
                ui.toast(&gettext("Choose at least one modifier"));
                return;
            }
            ui.setup(
                "apply",
                Some(config.to_toml()),
                &gettext("The hyper key is on"),
            )
            .await;
        });
    });
    let this = ui.clone();
    ui.remove.connect_clicked(move |_| {
        let ui = this.clone();
        glib::spawn_future_local(async move {
            ui.setup("disable", None, &gettext("The hyper key is off"))
                .await;
        });
    });

    ui.window.present();
    glib::spawn_future_local(async move {
        while ui.window.is_visible() {
            ui.refresh().await;
            glib::timeout_future(Duration::from_secs(2)).await;
        }
    });
}

/// Finds translations relative to the program: /usr/bin/hyperkey uses
/// /usr/share/locale. Without a match the texts stay English.
fn init_translations() {
    // SAFETY: called first in main, while there is only one thread.
    unsafe { setlocale(LocaleCategory::LcAll, "") };
    let locale_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.join("share/locale")));
    if let Some(dir) = locale_dir {
        let ready = bindtextdomain(DOMAIN, dir)
            .and_then(|_| bind_textdomain_codeset(DOMAIN, "UTF-8"))
            .and_then(|_| textdomain(DOMAIN));
        if let Err(e) = ready {
            eprintln!("cannot load translations: {e}");
        }
    }
}

fn main() -> glib::ExitCode {
    init_translations();
    let app = adw::Application::builder()
        .application_id("io.github.rockschtar.hyperkey")
        .build();
    app.connect_activate(activate);
    app.run()
}
