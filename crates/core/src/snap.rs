//! Where a window goes for a tiling action. Pure geometry over the work area.

use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Left,
    Right,
    Center,
    Maximize,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Tile {
    pub const ALL: &'static [Tile] = &[Tile::Left, Tile::Right, Tile::Center, Tile::Maximize, Tile::TopLeft, Tile::TopRight, Tile::BottomLeft, Tile::BottomRight];

    pub fn name(self) -> &'static str {
        match self {
            Tile::Left => "Snap left",
            Tile::Right => "Snap right",
            Tile::Center => "Center",
            Tile::Maximize => "Maximize",
            Tile::TopLeft => "Top left",
            Tile::TopRight => "Top right",
            Tile::BottomLeft => "Bottom left",
            Tile::BottomRight => "Bottom right",
        }
    }
}

/// Place a window into `work` (the usable monitor rectangle).
pub fn place(work: Rect, tile: Tile) -> Rect {
    let (x, y, w, h) = (work.x, work.y, work.w, work.h);
    let half_w = (w / 2.0).round();
    let half_h = (h / 2.0).round();
    match tile {
        Tile::Left => rect(x, y, half_w, h),
        Tile::Right => rect(x + half_w, y, w - half_w, h),
        Tile::Center => {
            let nw = (w * 0.7).round();
            let nh = (h * 0.7).round();
            rect(x + ((w - nw) / 2.0).round(), y + ((h - nh) / 2.0).round(), nw, nh)
        }
        Tile::Maximize => work,
        Tile::TopLeft => rect(x, y, half_w, half_h),
        Tile::TopRight => rect(x + half_w, y, w - half_w, half_h),
        Tile::BottomLeft => rect(x, y + half_h, half_w, h - half_h),
        Tile::BottomRight => rect(x + half_w, y + half_h, w - half_w, h - half_h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn halves_and_quadrants_cover_the_work_area() {
        let work = rect(100.0, 50.0, 1920.0, 1080.0);
        let left = place(work, Tile::Left);
        let right = place(work, Tile::Right);
        assert_eq!(left.w + right.w, work.w);
        assert_eq!(left.right(), right.x);
        assert_eq!(place(work, Tile::Maximize), work);
        let c = place(work, Tile::Center);
        assert!((c.w - work.w * 0.7).abs() < 1.0);
        assert!(c.x > work.x && c.right() < work.right());
        let tl = place(work, Tile::TopLeft);
        let br = place(work, Tile::BottomRight);
        assert_eq!(tl.right(), br.x);
        assert_eq!(tl.bottom(), br.y);
    }
}
