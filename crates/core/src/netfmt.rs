//! Network throughput formatting and a tiny rolling sparkline. Pure numbers.

use std::collections::VecDeque;

/// Human-readable rate from bytes per second, e.g. `1.2 MB/s`.
pub fn rate(bytes_per_sec: f64) -> String {
    let v = bytes_per_sec.max(0.0);
    const UNITS: &[&str] = &["B/s", "KB/s", "MB/s", "GB/s", "TB/s"];
    let mut x = v;
    let mut i = 0;
    while x >= 1000.0 && i + 1 < UNITS.len() {
        x /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{:.0} {}", x, UNITS[i])
    } else if x >= 100.0 {
        format!("{:.0} {}", x, UNITS[i])
    } else if x >= 10.0 {
        format!("{:.1} {}", x, UNITS[i])
    } else {
        format!("{:.2} {}", x, UNITS[i])
    }
}

/// Compact pair for the bar island: `↓1.2MB ↑80KB`.
pub fn pair(down: f64, up: f64) -> String {
    format!("↓{} ↑{}", short(down), short(up))
}

fn short(bytes_per_sec: f64) -> String {
    let v = bytes_per_sec.max(0.0);
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut x = v;
    let mut i = 0;
    while x >= 1000.0 && i + 1 < UNITS.len() {
        x /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{:.0}{}", x, UNITS[i])
    } else if x >= 10.0 {
        format!("{:.0}{}", x, UNITS[i])
    } else {
        format!("{:.1}{}", x, UNITS[i])
    }
}

/// Rolling history of (down, up) samples for a sparkline, newest last.
#[derive(Clone, Debug, Default)]
pub struct Spark {
    pub max: usize,
    pub samples: VecDeque<(f32, f32)>,
}

impl Spark {
    pub fn new(max: usize) -> Self {
        Self { max: max.max(2), samples: VecDeque::new() }
    }

    pub fn push(&mut self, down: f32, up: f32) {
        self.samples.push_back((down.max(0.0), up.max(0.0)));
        while self.samples.len() > self.max {
            self.samples.pop_front();
        }
    }

    /// Peak of either channel, at least `floor`.
    pub fn peak(&self, floor: f32) -> f32 {
        self.samples.iter().flat_map(|(d, u)| [*d, *u]).fold(floor, f32::max)
    }

    /// Normalised 0–1 heights for one channel (`0` = down, `1` = up), padded on the left.
    pub fn heights(&self, channel: usize, width: usize) -> Vec<f32> {
        let peak = self.peak(1.0);
        let mut h: Vec<f32> = self.samples.iter().map(|(d, u)| if channel == 0 { *d } else { *u } / peak).collect();
        while h.len() < width {
            h.insert(0, 0.0);
        }
        if h.len() > width {
            h.drain(0..h.len() - width);
        }
        h
    }
}

/// Battery / power reading the shell can show. Watts and ETA are optional.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PowerRead {
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
    /// Discharge or charge rate in watts, when known.
    pub watts: Option<f32>,
    /// Estimated minutes remaining (discharge) or to full (charge).
    pub minutes: Option<u32>,
}

impl PowerRead {
    pub fn label(self) -> String {
        let mut parts = vec![format!("{}%", self.percent)];
        if let Some(w) = self.watts {
            parts.push(format!("{w:.1} W"));
        }
        if let Some(m) = self.minutes {
            parts.push(eta(m));
        }
        parts.join(" · ")
    }
}

pub fn eta(minutes: u32) -> String {
    if minutes >= 60 {
        let h = minutes / 60;
        let m = minutes % 60;
        if m == 0 {
            format!("{h} h")
        } else {
            format!("{h} h {m} min")
        }
    } else {
        format!("{minutes} min")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_read_cleanly() {
        assert_eq!(rate(0.0), "0 B/s");
        assert_eq!(rate(800.0), "800 B/s");
        assert_eq!(rate(12_500.0), "12.5 KB/s");
        assert_eq!(rate(1_250_000.0), "1.25 MB/s");
        assert!(pair(1_000_000.0, 50_000.0).contains('↓'));
    }

    #[test]
    fn spark_pads_and_peaks() {
        let mut s = Spark::new(4);
        s.push(100.0, 10.0);
        s.push(200.0, 20.0);
        assert_eq!(s.peak(1.0), 200.0);
        let h = s.heights(0, 4);
        assert_eq!(h.len(), 4);
        assert_eq!(h[0], 0.0);
        assert!((h[3] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn power_label_and_eta() {
        assert_eq!(eta(45), "45 min");
        assert_eq!(eta(120), "2 h");
        assert_eq!(eta(90), "1 h 30 min");
        let p = PowerRead { percent: 72, charging: false, plugged: false, watts: Some(12.5), minutes: Some(180) };
        assert!(p.label().contains("72%"));
        assert!(p.label().contains("12.5 W"));
    }
}
