//! Several live things the pill can show at once. Pure priority and cycling; no OS code.

use crate::thermal::Level;

/// One thing that may appear in the closed pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Volume,
    Shot,
    Toast,
    Code,
    Heat,
    Timer,
    Media,
    Next,
    Agents,
    Focus,
    Profile,
}

impl Kind {
    /// Higher wins when only one face is shown; others stay in the stack.
    pub fn rank(self) -> u8 {
        match self {
            Kind::Volume => 100,
            Kind::Shot => 90,
            Kind::Toast => 85,
            Kind::Code => 80,
            Kind::Heat => 75,
            Kind::Timer => 60,
            Kind::Focus => 55,
            Kind::Media => 50,
            Kind::Next => 40,
            Kind::Agents => 30,
            Kind::Profile => 20,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    pub kind: Kind,
    /// Stable id within a kind (toast id, profile name, …). Empty when unique by kind.
    pub key: String,
}

/// Ordered stack of live activities, highest priority first. Cycling walks this list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    items: Vec<Live>,
    /// Index into `items` for the face currently shown when cycling.
    face: usize,
}

impl Stack {
    pub fn from_parts(
        volume: bool,
        shot: bool,
        toast: bool,
        code: bool,
        heat: Option<Level>,
        timer: bool,
        focus: bool,
        media_playing: bool,
        media_paused: bool,
        next: bool,
        agents: bool,
        profile: Option<&str>,
    ) -> Self {
        let mut items = Vec::new();
        let push = |items: &mut Vec<Live>, kind: Kind, key: &str| {
            items.push(Live { kind, key: key.into() });
        };
        if volume {
            push(&mut items, Kind::Volume, "");
        }
        if shot {
            push(&mut items, Kind::Shot, "");
        }
        if toast {
            push(&mut items, Kind::Toast, "");
        }
        if code {
            push(&mut items, Kind::Code, "");
        }
        if heat == Some(Level::Hot) || heat == Some(Level::Warm) {
            push(&mut items, Kind::Heat, "");
        }
        if timer {
            push(&mut items, Kind::Timer, "");
        }
        if focus {
            push(&mut items, Kind::Focus, "");
        }
        if media_playing {
            push(&mut items, Kind::Media, "play");
        }
        if next {
            push(&mut items, Kind::Next, "");
        }
        if agents {
            push(&mut items, Kind::Agents, "");
        }
        if media_paused && !media_playing {
            push(&mut items, Kind::Media, "pause");
        }
        if let Some(p) = profile.filter(|p| !p.is_empty()) {
            push(&mut items, Kind::Profile, p);
        }
        items.sort_by(|a, b| b.kind.rank().cmp(&a.kind.rank()).then(a.key.cmp(&b.key)));
        items.dedup_by(|a, b| a.kind == b.kind && a.key == b.key);
        Self { items, face: 0 }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn items(&self) -> &[Live] {
        &self.items
    }

    /// The activity the closed pill should show right now.
    pub fn face(&self) -> Option<&Live> {
        self.items.get(self.face.min(self.items.len().saturating_sub(1)))
    }

    /// Advance to the next activity when several are live. No-op when at most one.
    pub fn cycle(&mut self) {
        if self.items.len() > 1 {
            self.face = (self.face + 1) % self.items.len();
        }
    }

    /// Keep the face on the same kind/key after a rebuild when possible.
    pub fn keep_face(&mut self, kind: Kind, key: &str) {
        if let Some(i) = self.items.iter().position(|l| l.kind == kind && l.key == key) {
            self.face = i;
        } else {
            self.face = 0;
        }
    }

    pub fn set_face(&mut self, i: usize) {
        if !self.items.is_empty() {
            self.face = i % self.items.len();
        }
    }
}

/// Quick actions for a dropped file on the shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShelfAct {
    CopyPath,
    OpenFolder,
    Remove,
    /// Drag out is handled by the shell; listed for completeness.
    DragOut,
}

impl ShelfAct {
    pub const ALL: &'static [ShelfAct] = &[ShelfAct::CopyPath, ShelfAct::OpenFolder, ShelfAct::Remove, ShelfAct::DragOut];

    pub fn name(self) -> &'static str {
        match self {
            ShelfAct::CopyPath => "Copy the path",
            ShelfAct::OpenFolder => "Show in folder",
            ShelfAct::Remove => "Remove",
            ShelfAct::DragOut => "Drag out",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_several_and_cycles() {
        let mut s = Stack::from_parts(false, false, true, false, Some(Level::Hot), true, false, true, false, false, false, Some("work"));
        assert!(s.len() >= 4);
        let first = s.face().unwrap().kind;
        assert_eq!(first, Kind::Toast);
        let n = s.len();
        s.cycle();
        assert_ne!(s.face().unwrap().kind, Kind::Toast);
        for _ in 1..n {
            s.cycle();
        }
        // Full loop returns to toast.
        assert_eq!(s.face().unwrap().kind, Kind::Toast);
    }

    #[test]
    fn keeps_face_across_rebuild() {
        let mut s = Stack::from_parts(false, false, true, false, None, true, false, true, false, false, false, None);
        s.cycle(); // leave toast
        let keep = s.face().unwrap().clone();
        let mut next = Stack::from_parts(false, false, true, false, None, true, false, true, false, false, false, None);
        next.keep_face(keep.kind, &keep.key);
        assert_eq!(next.face().unwrap().kind, keep.kind);
    }

    #[test]
    fn empty_when_idle() {
        let s = Stack::from_parts(false, false, false, false, None, false, false, false, false, false, false, None);
        assert!(s.is_empty());
        assert!(s.face().is_none());
    }

    #[test]
    fn warm_heat_is_live() {
        let s = Stack::from_parts(false, false, false, false, Some(Level::Warm), false, false, false, false, false, false, None);
        assert_eq!(s.face().map(|l| l.kind), Some(Kind::Heat));
    }
}
