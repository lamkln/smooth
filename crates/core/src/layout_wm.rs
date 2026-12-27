//! Auto-tile layouts for every visible window on a monitor. Pure geometry.

use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Master on the left (~55%), stack of the rest on the right.
    MasterStack,
    /// Equal-width columns across the work area.
    Columns,
    /// Up to four windows in a 2×2 grid; extras spill into more columns.
    Grid,
}

impl Layout {
    pub const ALL: &'static [Layout] = &[Layout::MasterStack, Layout::Columns, Layout::Grid];

    pub fn name(self) -> &'static str {
        match self {
            Layout::MasterStack => "Master stack",
            Layout::Columns => "Equal columns",
            Layout::Grid => "2×2 grid",
        }
    }
}

/// Gap between tiled windows, in the same units as `work`.
pub const GAP: f32 = 8.0;

/// Place `n` windows into `work` according to `layout`. Order is front-to-back (master first).
pub fn arrange(work: Rect, n: usize, layout: Layout) -> Vec<Rect> {
    if n == 0 {
        return vec![];
    }
    if n == 1 {
        return vec![inset(work, GAP)];
    }
    match layout {
        Layout::MasterStack => master_stack(work, n),
        Layout::Columns => columns(work, n),
        Layout::Grid => grid(work, n),
    }
}

fn inset(r: Rect, g: f32) -> Rect {
    rect(r.x + g, r.y + g, (r.w - 2.0 * g).max(1.0), (r.h - 2.0 * g).max(1.0))
}

fn master_stack(work: Rect, n: usize) -> Vec<Rect> {
    let inner = inset(work, GAP / 2.0);
    let master_w = (inner.w * 0.55).round();
    let stack_w = inner.w - master_w - GAP;
    let mut out = vec![rect(inner.x, inner.y, master_w, inner.h)];
    let stack_x = inner.x + master_w + GAP;
    let cell_h = ((inner.h - GAP * (n - 2) as f32) / (n - 1) as f32).max(1.0);
    for i in 0..n - 1 {
        let y = inner.y + i as f32 * (cell_h + GAP);
        out.push(rect(stack_x, y, stack_w.max(1.0), cell_h));
    }
    out
}

fn columns(work: Rect, n: usize) -> Vec<Rect> {
    let inner = inset(work, GAP / 2.0);
    let cell_w = ((inner.w - GAP * (n - 1) as f32) / n as f32).max(1.0);
    (0..n).map(|i| rect(inner.x + i as f32 * (cell_w + GAP), inner.y, cell_w, inner.h)).collect()
}

fn grid(work: Rect, n: usize) -> Vec<Rect> {
    let cols = ((n as f32).sqrt().ceil() as usize).max(1);
    let rows = ((n + cols - 1) / cols).max(1);
    let inner = inset(work, GAP / 2.0);
    let cell_w = ((inner.w - GAP * (cols - 1) as f32) / cols as f32).max(1.0);
    let cell_h = ((inner.h - GAP * (rows - 1) as f32) / rows as f32).max(1.0);
    (0..n)
        .map(|i| {
            let (c, r) = (i % cols, i / cols);
            rect(inner.x + c as f32 * (cell_w + GAP), inner.y + r as f32 * (cell_h + GAP), cell_w, cell_h)
        })
        .collect()
}

/// Suggested layered opacity steps (0–255) for per-window transparency.
pub const OPACITY_STEPS: &[u8] = &[255, 230, 204, 166]; // 100%, 90%, 80%, 65%

pub fn next_opacity(current: u8) -> u8 {
    let i = OPACITY_STEPS.iter().position(|&s| s == current).unwrap_or(0);
    OPACITY_STEPS[(i + 1) % OPACITY_STEPS.len()]
}

pub fn opacity_label(alpha: u8) -> String {
    format!("{}%", ((alpha as u32 * 100 + 127) / 255))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_stack_gives_master_more_width() {
        let work = rect(0.0, 0.0, 1920.0, 1080.0);
        let places = arrange(work, 3, Layout::MasterStack);
        assert_eq!(places.len(), 3);
        assert!(places[0].w > places[1].w);
        assert!((places[1].h - places[2].h).abs() < 1.0);
    }

    #[test]
    fn columns_are_equal() {
        let places = arrange(rect(10.0, 20.0, 1600.0, 900.0), 4, Layout::Columns);
        assert_eq!(places.len(), 4);
        let w = places[0].w;
        assert!(places.iter().all(|p| (p.w - w).abs() < 1.0));
        assert!((places.last().unwrap().right() - (10.0 + 1600.0 - GAP / 2.0)).abs() < 2.0);
    }

    #[test]
    fn grid_two_by_two() {
        let places = arrange(rect(0.0, 0.0, 1000.0, 1000.0), 4, Layout::Grid);
        assert_eq!(places.len(), 4);
        assert!((places[0].right() - places[1].x).abs() < GAP + 1.0);
        assert!((places[0].bottom() - places[2].y).abs() < GAP + 1.0);
    }

    #[test]
    fn opacity_cycles() {
        let mut a = 255u8;
        let mut seen = vec![a];
        for _ in 0..3 {
            a = next_opacity(a);
            seen.push(a);
        }
        assert_eq!(seen, vec![255, 230, 204, 166]);
        assert_eq!(next_opacity(166), 255);
        assert_eq!(opacity_label(255), "100%");
        assert_eq!(opacity_label(166), "65%");
    }
}
