//! When temperatures on the bar should warn. Pure rules; readings come from the platform.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// Package / thermal-zone temperature in °C, when known.
    pub cpu_c: Option<f32>,
    pub gpu_c: Option<f32>,
    /// 0–1, when known.
    pub gpu_util: Option<f32>,
    /// Hottest fixed drive, letter and °C.
    pub disk: Option<(char, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Soft warning.
    pub warn_c: f32,
    /// Strong warning for the pill.
    pub hot_c: f32,
}

impl Default for Limits {
    fn default() -> Self {
        Self { warn_c: 80.0, hot_c: 90.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warm,
    Hot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Cpu,
    Gpu,
    Disk(char),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alert {
    pub source: Source,
    pub celsius: f32,
    pub level: Level,
}

/// The hottest reading that crosses a limit, if any.
pub fn alert(r: &Reading, lim: Limits) -> Option<Alert> {
    let mut best: Option<Alert> = None;
    let consider = |best: &mut Option<Alert>, source: Source, c: f32| {
        let level = if c >= lim.hot_c {
            Level::Hot
        } else if c >= lim.warn_c {
            Level::Warm
        } else {
            return;
        };
        let next = Alert { source, celsius: c, level };
        if best.as_ref().is_none_or(|b| next.celsius > b.celsius || next.level == Level::Hot && b.level != Level::Hot) {
            *best = Some(next);
        }
    };
    if let Some(c) = r.cpu_c {
        consider(&mut best, Source::Cpu, c);
    }
    if let Some(c) = r.gpu_c {
        consider(&mut best, Source::Gpu, c);
    }
    if let Some((letter, c)) = r.disk {
        consider(&mut best, Source::Disk(letter), c);
    }
    best
}

/// Clamp user-facing thresholds into a sensible band.
pub fn repair(lim: &mut Limits) {
    if !lim.warn_c.is_finite() {
        lim.warn_c = 80.0;
    }
    if !lim.hot_c.is_finite() {
        lim.hot_c = 90.0;
    }
    lim.warn_c = lim.warn_c.clamp(60.0, 100.0);
    lim.hot_c = lim.hot_c.clamp(lim.warn_c + 5.0, 110.0);
}

pub fn label(source: Source) -> &'static str {
    match source {
        Source::Cpu => "CPU",
        Source::Gpu => "GPU",
        Source::Disk(_) => "Disk",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_when_cool_or_unknown() {
        assert_eq!(alert(&Reading::default(), Limits::default()), None);
        assert_eq!(alert(&Reading { cpu_c: Some(65.0), ..Default::default() }, Limits::default()), None);
    }
    #[test]
    fn warns_and_escalates() {
        let a = alert(&Reading { cpu_c: Some(82.0), gpu_c: Some(70.0), ..Default::default() }, Limits::default()).unwrap();
        assert_eq!((a.source, a.level), (Source::Cpu, Level::Warm));
        let a = alert(&Reading { cpu_c: Some(82.0), gpu_c: Some(95.0), ..Default::default() }, Limits::default()).unwrap();
        assert_eq!((a.source, a.level), (Source::Gpu, Level::Hot));
        let a = alert(&Reading { disk: Some(('C', 91.0)), ..Default::default() }, Limits::default()).unwrap();
        assert_eq!(a.source, Source::Disk('C'));
    }
    #[test]
    fn thresholds_are_clamped() {
        let mut lim = Limits { warn_c: 1.0, hot_c: 200.0 };
        repair(&mut lim);
        assert_eq!((lim.warn_c, lim.hot_c), (60.0, 110.0));
        let mut lim = Limits { warn_c: 95.0, hot_c: 90.0 };
        repair(&mut lim);
        assert!(lim.hot_c >= lim.warn_c + 5.0);
    }
}
