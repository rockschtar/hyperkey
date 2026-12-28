use crate::keys;
use serde::{Deserialize, Serialize};

pub const PATH: &str = "/etc/hyperkey/config.toml";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Key that becomes the hyper key, see `keys::TRIGGERS`.
    pub trigger: String,
    /// Key sent when the trigger is tapped on its own, see `keys::TAPS`.
    pub tap: String,
    /// Longest press, in milliseconds, that still counts as a tap.
    pub tap_timeout_ms: u64,
    pub modifiers: Vec<String>,
    /// Exact device names to use. Empty: detect keyboards automatically.
    pub devices: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trigger: "capslock".into(),
            tap: "escape".into(),
            tap_timeout_ms: 200,
            modifiers: keys::MODIFIERS.iter().map(|m| m.0.to_string()).collect(),
            devices: vec![],
        }
    }
}

/// The configuration translated to key codes.
#[derive(Debug, Clone)]
pub struct Resolved {
    pub trigger: u16,
    pub tap: Option<u16>,
    pub tap_timeout_ms: u64,
    pub modifiers: Vec<u16>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        config.resolve()?;
        Ok(config)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("config is always serializable")
    }

    pub fn resolve(&self) -> Result<Resolved, String> {
        let trigger = keys::code(keys::TRIGGERS, &self.trigger)
            .ok_or_else(|| format!("unknown trigger key \"{}\"", self.trigger))?;
        let tap = keys::code(keys::TAPS, &self.tap)
            .ok_or_else(|| format!("unknown tap key \"{}\"", self.tap))?;
        if self.modifiers.is_empty() {
            return Err("at least one modifier is required".into());
        }
        let modifiers = self
            .modifiers
            .iter()
            .map(|m| {
                keys::code(keys::MODIFIERS, m).ok_or_else(|| format!("unknown modifier \"{m}\""))
            })
            .collect::<Result<_, _>>()?;
        Ok(Resolved {
            trigger,
            tap: (tap != 0).then_some(tap),
            tap_timeout_ms: self.tap_timeout_ms,
            modifiers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() {
        let c = Config::default();
        assert_eq!(Config::parse(&c.to_toml()).unwrap(), c);
        assert_eq!(Config::parse("").unwrap(), c);
    }

    #[test]
    fn rejects_bad_values() {
        assert!(Config::parse("trigger = \"nope\"").is_err());
        assert!(Config::parse("modifiers = []").is_err());
        assert!(Config::parse("typo = 1").is_err());
    }
}
