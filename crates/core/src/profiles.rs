//! One-click desktop profiles: Work, Game, Focus, Chill.
//! Pure apply logic over `Config`; power plans are labels the shell resolves.

use crate::config::{Config, Glass, Hide, Island, LookPreset, MotionSpeed, MotionStyle, Theme};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Profile {
    #[default]
    Work,
    Game,
    Focus,
    Chill,
}

impl Profile {
    pub const ALL: &'static [Profile] = &[Profile::Work, Profile::Game, Profile::Focus, Profile::Chill];

    pub fn id(self) -> &'static str {
        match self {
            Profile::Work => "work",
            Profile::Game => "game",
            Profile::Focus => "focus",
            Profile::Chill => "chill",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Profile::Work => "Work",
            Profile::Game => "Game",
            Profile::Focus => "Focus",
            Profile::Chill => "Chill",
        }
    }

    pub fn parse(s: &str) -> Option<Profile> {
        match s.trim().to_ascii_lowercase().as_str() {
            "work" => Some(Profile::Work),
            "game" | "gaming" => Some(Profile::Game),
            "focus" => Some(Profile::Focus),
            "chill" | "relax" => Some(Profile::Chill),
            _ => None,
        }
    }

    /// Preferred Windows power overlay for the shell.
    pub fn power_hint(self) -> PowerHint {
        self.effect().power
    }

    pub fn effect(self) -> Effect {
        use Island::*;
        match self {
            Profile::Work => Effect {
                look_preset: LookPreset::CrispLight,
                theme: Some(Theme::Light),
                glass: Some(Glass::Live),
                game_mode: false,
                do_not_disturb: false,
                hide: Hide::Never,
                islands: vec![Disk, Memory, Cpu, Network, Status, Pill, Apps, Ai, Github],
                style: MotionStyle::Springy,
                speed: MotionSpeed::Normal,
                power: PowerHint::Balanced,
            },
            Profile::Game => Effect {
                look_preset: LookPreset::ObsidianMinimal,
                theme: Some(Theme::Dark),
                glass: Some(Glass::Solid),
                game_mode: true,
                do_not_disturb: true,
                hide: Hide::Always,
                islands: vec![Status, Pill, Apps],
                style: MotionStyle::Calm,
                speed: MotionSpeed::Snappy,
                power: PowerHint::Performance,
            },
            Profile::Focus => Effect {
                look_preset: LookPreset::FrostedDark,
                theme: Some(Theme::Dark),
                glass: Some(Glass::Wallpaper),
                game_mode: false,
                do_not_disturb: true,
                hide: Hide::Covered,
                islands: vec![Memory, Cpu, Status, Pill, Apps],
                style: MotionStyle::Calm,
                speed: MotionSpeed::Relaxed,
                power: PowerHint::Balanced,
            },
            Profile::Chill => Effect {
                look_preset: LookPreset::AdaptiveGlass,
                theme: Some(Theme::Auto),
                glass: Some(Glass::Live),
                game_mode: false,
                do_not_disturb: false,
                hide: Hide::Never,
                islands: vec![Disk, Memory, Cpu, Network, Status, Pill, Apps, Wallpaper],
                style: MotionStyle::Springy,
                speed: MotionSpeed::Relaxed,
                power: PowerHint::Efficiency,
            },
        }
    }

    /// Apply this profile onto `cfg`. Returns the power hint for the shell.
    pub fn apply(self, cfg: &mut Config) -> PowerHint {
        let e = self.effect();
        cfg.look.apply_preset(e.look_preset);
        if let Some(t) = e.theme {
            cfg.look.theme = t;
        }
        if let Some(g) = e.glass {
            cfg.look.glass = g;
        }
        cfg.look.style = e.style;
        cfg.look.speed = e.speed;
        cfg.games.force = e.game_mode;
        if matches!(self, Profile::Game) {
            cfg.games.step_aside = true;
        }
        cfg.alerts.do_not_disturb = e.do_not_disturb;
        cfg.bar.hide = e.hide;
        cfg.bar.order = e.islands;
        cfg.repair();
        cfg.profile = Some(self);
        e.power
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerHint {
    Efficiency,
    Balanced,
    Performance,
}

/// Snapshot of settings a profile owns (subset of `Config`).
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub look_preset: LookPreset,
    pub theme: Option<Theme>,
    pub glass: Option<Glass>,
    pub game_mode: bool,
    pub do_not_disturb: bool,
    pub hide: Hide,
    pub islands: Vec<Island>,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub power: PowerHint,
}

/// Convenience: apply by id string.
pub fn apply_named(cfg: &mut Config, name: &str) -> Option<PowerHint> {
    Profile::parse(name).map(|p| p.apply(cfg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_and_game_flip_the_right_levers() {
        let mut c = Config::default();
        Profile::Work.apply(&mut c);
        assert!(!c.games.force);
        assert!(!c.alerts.do_not_disturb);
        assert_eq!(c.look.theme, Theme::Light);
        assert!(c.bar.order.contains(&Island::Github));

        Profile::Game.apply(&mut c);
        assert!(c.games.force);
        assert!(c.alerts.do_not_disturb);
        assert_eq!(c.bar.hide, Hide::Always);
        assert!(!c.bar.order.contains(&Island::Network));
        assert_eq!(c.profile, Some(Profile::Game));
    }

    #[test]
    fn focus_and_chill() {
        let mut c = Config::default();
        assert_eq!(apply_named(&mut c, "focus"), Some(PowerHint::Balanced));
        assert!(c.alerts.do_not_disturb);
        assert_eq!(c.look.speed, MotionSpeed::Relaxed);
        assert_eq!(apply_named(&mut c, "chill"), Some(PowerHint::Efficiency));
        assert_eq!(c.look.preset, LookPreset::AdaptiveGlass);
    }

    #[test]
    fn parse_aliases() {
        assert_eq!(Profile::parse("GAMING"), Some(Profile::Game));
        assert_eq!(Profile::parse("relax"), Some(Profile::Chill));
        assert_eq!(Profile::parse("nope"), None);
    }
}
