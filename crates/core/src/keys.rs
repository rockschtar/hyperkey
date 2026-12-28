//! Linux key codes (see linux/input-event-codes.h) used by Hyperkey.

pub const ESC: u16 = 1;
pub const BACKSPACE: u16 = 14;
pub const TAB: u16 = 15;
pub const LEFTCTRL: u16 = 29;
pub const LEFTSHIFT: u16 = 42;
pub const RIGHTSHIFT: u16 = 54;
pub const LEFTALT: u16 = 56;
pub const SPACE: u16 = 57;
pub const CAPSLOCK: u16 = 58;
pub const SCROLLLOCK: u16 = 70;
pub const RIGHTCTRL: u16 = 97;
pub const RIGHTALT: u16 = 100;
pub const INSERT: u16 = 110;
pub const PAUSE: u16 = 119;
pub const LEFTMETA: u16 = 125;
pub const RIGHTMETA: u16 = 126;
pub const MENU: u16 = 127;
pub const F13: u16 = 183;

/// Marks a text for translation without translating it: xgettext collects it,
/// and the UI looks it up when showing it.
const fn n_(text: &'static str) -> &'static str {
    text
}

/// Keys that may act as the hyper key: config name, code, label.
pub const TRIGGERS: &[(&str, u16, &str)] = &[
    ("capslock", CAPSLOCK, n_("Caps Lock")),
    ("rightctrl", RIGHTCTRL, n_("Right Ctrl")),
    ("rightalt", RIGHTALT, n_("Right Alt (AltGr)")),
    ("rightmeta", RIGHTMETA, n_("Right Super")),
    ("rightshift", RIGHTSHIFT, n_("Right Shift")),
    ("menu", MENU, n_("Menu")),
    ("scrolllock", SCROLLLOCK, n_("Scroll Lock")),
    ("pause", PAUSE, n_("Pause")),
    ("insert", INSERT, n_("Insert")),
    ("f13", F13, n_("F13")),
];

/// What a short tap may send. Code 0 means nothing.
pub const TAPS: &[(&str, u16, &str)] = &[
    ("escape", ESC, n_("Escape")),
    ("capslock", CAPSLOCK, n_("Caps Lock")),
    ("backspace", BACKSPACE, n_("Backspace")),
    ("tab", TAB, n_("Tab")),
    ("none", 0, n_("Nothing")),
];

pub const MODIFIERS: &[(&str, u16, &str)] = &[
    ("ctrl", LEFTCTRL, n_("Ctrl")),
    ("alt", LEFTALT, n_("Alt")),
    ("shift", LEFTSHIFT, n_("Shift")),
    ("super", LEFTMETA, n_("Super")),
];

pub fn code(table: &[(&str, u16, &str)], name: &str) -> Option<u16> {
    table.iter().find(|k| k.0 == name).map(|k| k.1)
}

pub fn is_modifier(code: u16) -> bool {
    matches!(
        code,
        LEFTCTRL | LEFTSHIFT | RIGHTSHIFT | LEFTALT | RIGHTCTRL | RIGHTALT | LEFTMETA | RIGHTMETA
    )
}
