//! Window position and size on one or more monitors, in physical pixels.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Area {
    pub fn right(&self) -> i32 { self.x + self.w }
    pub fn bottom(&self) -> i32 { self.y + self.h }
    fn shared(&self, o: &Area) -> i64 {
        let w = self.right().min(o.right()) - self.x.max(o.x);
        let h = self.bottom().min(o.bottom()) - self.y.max(o.y);
        if w <= 0 || h <= 0 { 0 } else { w as i64 * h as i64 }
    }
}

/// The work area that holds most of the window. The first one (primary monitor) when it is on none of them.
pub fn home(a: Area, work: &[Area]) -> Area {
    work.iter().copied().rev().max_by_key(|m| a.shared(m)).filter(|m| a.shared(m) > 0).or(work.first().copied()).unwrap_or(a)
}

fn inside(a: Area, m: Area) -> Area {
    let (w, h) = (a.w.min(m.w), a.h.min(m.h));
    Area { x: a.x.clamp(m.x, m.right() - w), y: a.y.clamp(m.y, m.bottom() - h), w, h }
}

/// Puts a small window next to a cell, or on the other side of it when there is no room.
pub fn beside(cell: Area, (w, h): (i32, i32), gap: i32, below: bool, work: &[Area]) -> Area {
    let m = home(cell, work);
    let (x, y) = if below {
        (cell.x + (cell.w - w) / 2, if cell.bottom() + gap + h <= m.bottom() || cell.y - gap - h < m.y { cell.bottom() + gap } else { cell.y - gap - h })
    } else {
        (if cell.x - gap - w >= m.x || cell.right() + gap + w > m.right() { cell.x - gap - w } else { cell.right() + gap }, cell.y)
    };
    inside(Area { x, y, w, h }, m)
}

/// Moves the window back when its header cannot be reached with the mouse.
pub fn reachable(a: Area, work: &[Area], scale: f32) -> Area {
    let px = |v: f32| (v * scale).round() as i32;
    let header = Area { h: px(30.0).min(a.h), ..a };
    let grip = |m: &Area| {
        header.right().min(m.right()) - header.x.max(m.x) >= px(90.0).min(a.w) && header.y >= m.y && header.bottom() <= m.bottom()
    };
    if work.is_empty() || work.iter().any(grip) { a } else { inside(a, home(a, work)) }
}

/// Edges closer than `near` stick to the edge of the work area.
pub fn snap(a: Area, work: &[Area], near: i32) -> Area {
    let m = home(a, work);
    let pull = |v: i32, len: i32, lo: i32, hi: i32| {
        if (v - lo).abs() <= near { lo } else if (v + len - hi).abs() <= near { hi - len } else { v }
    };
    Area { x: pull(a.x, a.w, m.x, m.right()), y: pull(a.y, a.h, m.y, m.bottom()), ..a }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge { Left, Right, Top, Bottom, TopLeft, TopRight, BottomLeft, BottomRight }
/// Edge or corner under a point of the window. Corners reach further than edges.
pub fn edge(x: i32, y: i32, w: i32, h: i32, scale: f32) -> Option<Edge> {
    let px = |v: f32| (v * scale).round() as i32;
    let side = |near: i32| ((x < near) as i8 - (x >= w - near) as i8, (y < near) as i8 - (y >= h - near) as i8);
    let (thin, wide) = (side(px(5.0)), side(px(14.0)));
    if thin == (0, 0) { return None }
    let corner = wide.0 != 0 && wide.1 != 0;
    Some(match if corner { wide } else { thin } {
        (1, 1) => Edge::TopLeft, (-1, 1) => Edge::TopRight, (1, -1) => Edge::BottomLeft, (-1, -1) => Edge::BottomRight,
        (1, _) => Edge::Left, (-1, _) => Edge::Right, (_, 1) => Edge::Top, _ => Edge::Bottom,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Preset { Small, Medium, Large, Full }
/// Resizes on the current monitor. The sides nearest to the edge of the monitor stay in place.
pub fn preset(p: Preset, a: Area, work: &[Area], scale: f32) -> Area {
    let m = home(a, work);
    let (w, h) = match p { Preset::Small => (300.0, 280.0), Preset::Medium => (620.0, 500.0), Preset::Large => (1040.0, 740.0), Preset::Full => return m };
    let (w, h) = ((w * scale).round() as i32, (h * scale).round() as i32);
    let keep = |v: i32, len: i32, lo: i32, hi: i32, new: i32| if v - lo <= hi - v - len { v } else { v + len - new };
    inside(Area { x: keep(a.x, a.w, m.x, m.right(), w), y: keep(a.y, a.h, m.y, m.bottom(), h), w, h }, m)
}
/// How far a window can grow to the left and to the right. It stays where it is as far as there is room.
pub fn grow(a: Area, by: i32, work: &[Area]) -> (i32, i32) {
    let m = home(a, work);
    let (left, right) = ((a.x - m.x).max(0), (m.right() - a.right()).max(0));
    if right >= by { (0, by) } else if left >= by { (by, 0) } else { (left.min(by - right), right) }
}
/// First start: top right corner of the primary monitor.
pub fn first(work: &[Area], scale: f32) -> Area {
    let m = work.first().copied().unwrap_or(Area { x: 0, y: 0, w: 1280, h: 720 });
    let gap = (16.0 * scale).round() as i32;
    let a = preset(Preset::Medium, Area { x: m.right() - 1, y: m.y, w: 1, h: 1 }, work, scale);
    inside(Area { x: a.x - gap, y: a.y + gap, ..a }, m)
}
