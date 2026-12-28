//! Reads real keyboards exclusively and writes to one virtual keyboard.
use evdev::{uinput::VirtualDevice, AttributeSet, Device, EventType, InputEvent, KeyCode, LedCode};
use hyperkey_core::{engine::Key, keys, Config, Engine};
use std::{
    collections::HashSet,
    io,
    os::fd::AsRawFd,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const VIRTUAL_NAME: &str = "Hyperkey Virtual Keyboard";
const RESCAN: Duration = Duration::from_secs(2);

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn is_keyboard(device: &Device) -> bool {
    let Some(keys) = device.supported_keys() else {
        return false;
    };
    let typing = [
        KeyCode::KEY_A,
        KeyCode::KEY_Z,
        KeyCode::KEY_SPACE,
        KeyCode::KEY_ENTER,
    ];
    // Mice and macro devices often claim every key; grabbing them would lose
    // their pointer events.
    typing.iter().all(|&k| keys.contains(k))
        && device
            .supported_relative_axes()
            .is_none_or(|a| a.iter().next().is_none())
        && device
            .supported_absolute_axes()
            .is_none_or(|a| a.iter().next().is_none())
}

fn wanted(device: &Device, config: &Config) -> bool {
    let name = device.name().unwrap_or_default();
    if name == VIRTUAL_NAME {
        return false;
    }
    if config.devices.is_empty() {
        is_keyboard(device)
    } else {
        config.devices.iter().any(|d| d == name)
    }
}

pub fn list(config: &Config) {
    let mut devices: Vec<_> = evdev::enumerate().collect();
    devices.sort_by_key(|(path, _)| path.clone());
    if devices.is_empty() {
        eprintln!("No readable input devices. Try again with sudo.");
    }
    for (path, device) in devices {
        let mark = if wanted(&device, config) {
            "use "
        } else {
            "skip"
        };
        println!(
            "{mark}  {}  {}",
            path.display(),
            device.name().unwrap_or("?")
        );
    }
}

fn virtual_keyboard() -> io::Result<VirtualDevice> {
    // Every KEY_* code, but no BTN_* code: those would make it look like a mouse.
    let keys: AttributeSet<KeyCode> = (1..0x100).chain(0x160..0x220).map(KeyCode::new).collect();
    VirtualDevice::builder()?
        .name(VIRTUAL_NAME)
        .with_keys(&keys)?
        .build()
}

fn send(keyboard: &mut VirtualDevice, keys: &[Key]) -> Result<(), String> {
    // One report per key, so that modifiers arrive before the key they modify.
    for &(code, value) in keys {
        keyboard
            .emit(&[InputEvent::new(EventType::KEY.0, code, value)])
            .map_err(|e| format!("cannot write to the virtual keyboard: {e}"))?;
    }
    Ok(())
}

/// Grabs the device unless a key is down: its release would get lost and the
/// desktop would repeat that key forever. Returns whether it is grabbed.
fn try_grab(device: &mut Device) -> io::Result<bool> {
    let idle = |d: &Device| d.get_key_state().map(|k| k.iter().next().is_none());
    if !idle(device)? {
        return Ok(false);
    }
    device.grab()?;
    if !idle(device)? {
        device.ungrab()?;
        return Ok(false);
    }
    // Drop what was queued before the grab; the desktop has already seen it.
    loop {
        match device.fetch_events() {
            Ok(events) => events.for_each(drop),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

struct Keyboards<'a> {
    config: &'a Config,
    seen: HashSet<PathBuf>,
    waiting: Vec<(PathBuf, Device)>,
    active: Vec<(PathBuf, Device)>,
}

impl Keyboards<'_> {
    fn scan(&mut self) {
        let Ok(dir) = std::fs::read_dir("/dev/input") else {
            return;
        };
        let present: HashSet<PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("event"))
            })
            .collect();
        self.seen.retain(|p| present.contains(p));
        for path in present {
            if self.seen.contains(&path) {
                continue;
            }
            // Not marked as seen on failure, so a device still being set up is retried.
            let Ok(device) = Device::open(&path) else {
                continue;
            };
            self.seen.insert(path.clone());
            if wanted(&device, self.config) && device.set_nonblocking(true).is_ok() {
                self.waiting.push((path, device));
            }
        }
    }

    fn caps_lock_on(&self) -> bool {
        self.waiting.iter().any(|(_, d)| {
            d.get_led_state()
                .is_ok_and(|leds| leds.contains(LedCode::LED_CAPSL))
        })
    }

    fn grab_waiting(&mut self) {
        for (path, mut device) in std::mem::take(&mut self.waiting) {
            match try_grab(&mut device) {
                Ok(true) => {
                    println!(
                        "using {} ({})",
                        device.name().unwrap_or("?"),
                        path.display()
                    );
                    self.active.push((path, device));
                }
                Ok(false) => self.waiting.push((path, device)),
                Err(e) => eprintln!("cannot use {}: {e}", path.display()),
            }
        }
    }
}

pub fn run(config: &Config, timeout: Option<u64>) -> Result<(), String> {
    let mut engine = Engine::new(config.resolve()?);

    if let Some(seconds) = timeout {
        // A separate thread, so that it also works if the main loop hangs.
        // The kernel drops all grabs when the process ends.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            STOP.store(true, Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(1));
            std::process::exit(0);
        });
    }
    let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    unsafe {
        libc::signal(libc::SIGINT, handler);
        libc::signal(libc::SIGTERM, handler);
    }

    let mut keyboard =
        virtual_keyboard().map_err(|e| format!("cannot create a virtual keyboard: {e}"))?;
    // Let the desktop pick up the new keyboard before the real ones go silent.
    std::thread::sleep(Duration::from_millis(500));

    let mut keyboards = Keyboards {
        config,
        seen: HashSet::new(),
        waiting: vec![],
        active: vec![],
    };
    let start = Instant::now();
    let mut last_scan: Option<Instant> = None;

    let result = (|| -> Result<(), String> {
        while !STOP.load(Ordering::Relaxed) {
            if last_scan.is_none_or(|t| t.elapsed() >= RESCAN) {
                keyboards.scan();
                // With Caps Lock as the trigger, nobody could switch it off anymore.
                if last_scan.is_none() && config.trigger == "capslock" && keyboards.caps_lock_on() {
                    println!("switching Caps Lock off");
                    send(&mut keyboard, &[(keys::CAPSLOCK, 1), (keys::CAPSLOCK, 0)])?;
                }
                if last_scan.is_none() && keyboards.waiting.is_empty() {
                    eprintln!("no keyboard found yet, waiting for one");
                }
                last_scan = Some(Instant::now());
            }
            keyboards.grab_waiting();

            let mut fds: Vec<libc::pollfd> = keyboards
                .active
                .iter()
                .map(|(_, d)| libc::pollfd {
                    fd: d.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                })
                .collect();
            let wait = if keyboards.waiting.is_empty() {
                500
            } else {
                50
            };
            let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, wait) };
            if ready <= 0 {
                continue; // Timeout, or a signal that the loop condition handles.
            }

            let mut gone = vec![];
            for (i, fd) in fds.iter().enumerate().filter(|(_, fd)| fd.revents != 0) {
                debug_assert_eq!(fd.fd, keyboards.active[i].1.as_raw_fd());
                match keyboards.active[i].1.fetch_events() {
                    Ok(events) => {
                        let now = start.elapsed().as_millis() as u64;
                        for event in events.filter(|e| e.event_type() == EventType::KEY) {
                            let keys = engine.handle(event.code(), event.value(), now);
                            send(&mut keyboard, &keys)?;
                            if engine.emergency_exit() {
                                println!("Ctrl+Space+Escape pressed, stopping");
                                return Ok(());
                            }
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(_) => gone.push(i),
                }
            }
            for i in gone.into_iter().rev() {
                let (path, _) = keyboards.active.remove(i);
                println!("lost {}", path.display());
                keyboards.seen.remove(&path);
                send(&mut keyboard, &engine.reset())?;
            }
        }
        Ok(())
    })();
    // Never leave a key stuck, whatever the reason for stopping.
    let released = send(&mut keyboard, &engine.reset());
    result.and(released)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Creates a real (silent) device: `cargo test -- --ignored`
    #[test]
    #[ignore = "needs write access to /dev/uinput"]
    fn virtual_keyboard_is_only_a_keyboard() {
        let _keyboard = virtual_keyboard().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let all = std::fs::read_to_string("/proc/bus/input/devices").unwrap();
        let entry = all
            .split("\n\n")
            .find(|d| d.contains(VIRTUAL_NAME))
            .unwrap();
        let handlers = entry.lines().find(|l| l.starts_with("H:")).unwrap();
        println!("{handlers}");
        assert!(handlers.contains("kbd"));
        assert!(!handlers.contains("mouse") && !handlers.contains("js"));
    }
}
