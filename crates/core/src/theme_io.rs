//! Export and import a shareable Appearance snippet (TOML or compact JSON).

use crate::config::{Glass, Look, LookPreset, MotionSpeed, MotionStyle, Theme};
use serde::{Deserialize, Serialize};

/// The shareable subset of Appearance Studio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThemeSnippet {
    pub theme: Theme,
    pub glass: Glass,
    pub tint: f32,
    pub opacity: f32,
    pub radius: f32,
    pub scale: f32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub accent: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub preset: LookPreset,
}

impl ThemeSnippet {
    pub fn from_look(look: &Look) -> Self {
        Self {
            theme: look.theme,
            glass: look.glass,
            tint: look.tint,
            opacity: look.opacity,
            radius: look.radius,
            scale: look.scale,
            accent: look.accent.clone(),
            style: look.style,
            speed: look.speed,
            preset: look.preset,
        }
    }

    pub fn apply(&self, look: &mut Look) {
        // Snippet carries resolved values; do not re-run `apply_preset` or it would wipe custom tweaks.
        look.theme = self.theme;
        look.glass = self.glass;
        look.tint = self.tint;
        look.opacity = self.opacity;
        look.radius = self.radius;
        look.scale = self.scale;
        look.accent = self.accent.clone();
        look.style = self.style;
        look.speed = self.speed;
        look.preset = self.preset;
    }

    pub fn export_toml(&self) -> String {
        let body = toml::to_string_pretty(self).unwrap_or_default();
        format!("# Smooth theme\n[look]\n{}", strip_table(&body))
    }

    pub fn export_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".into())
    }

    pub fn import(text: &str) -> Option<Self> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        if t.starts_with('{') {
            return serde_json::from_str(t).ok();
        }
        // Accept full config, `[look]` fragment, or bare keys.
        if let Ok(table) = t.parse::<toml::Table>() {
            if let Some(look) = table.get("look") {
                return look.clone().try_into().ok();
            }
            return toml::Value::Table(table).try_into().ok();
        }
        let wrapped = format!("[look]\n{t}");
        let table: toml::Table = wrapped.parse().ok()?;
        table.get("look")?.clone().try_into().ok()
    }
}

fn strip_table(s: &str) -> String {
    s.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Look;

    #[test]
    fn round_trip_toml_and_json() {
        let mut look = Look::default();
        look.apply_preset(LookPreset::FrostedDark);
        look.opacity = 0.18;
        let snip = ThemeSnippet::from_look(&look);
        let toml = snip.export_toml();
        assert!(toml.contains("[look]"));
        let back = ThemeSnippet::import(&toml).unwrap();
        assert_eq!(back.preset, LookPreset::FrostedDark);
        assert!((back.opacity - 0.18).abs() < 1e-4);

        let json = snip.export_json();
        let j = ThemeSnippet::import(&json).unwrap();
        assert_eq!(j.theme, Theme::Dark);
    }

    #[test]
    fn import_applies_to_look() {
        let text = r#"
            theme = "light"
            glass = "live"
            tint = 0.5
            opacity = 0.05
            radius = 0.9
            scale = 1.0
            style = "springy"
            speed = "snappy"
            preset = "crisp-light"
        "#;
        let snip = ThemeSnippet::import(text).unwrap();
        let mut look = Look::default();
        snip.apply(&mut look);
        assert_eq!(look.theme, Theme::Light);
        assert_eq!(look.speed, MotionSpeed::Snappy);
    }
}
