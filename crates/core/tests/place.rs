use playvas_calendar_core::place::*;

const fn a(x: i32, y: i32, w: i32, h: i32) -> Area { Area { x, y, w, h } }
/// Wide primary, a portrait monitor on the right, one above.
const WORK: [Area; 3] = [a(0, 0, 2560, 1040), a(2560, 0, 1080, 1872), a(0, -1080, 1920, 1032)];

#[test]
fn a_window_in_reach_is_not_moved() {
    for w in [a(100, 100, 600, 500), a(2400, 10, 400, 300), a(-300, 20, 600, 400), a(2600, 1700, 500, 900), a(10, -1080, 300, 200)] {
        assert_eq!(reachable(w, &WORK, 1.0), w);
    }
}

#[test]
fn a_lost_window_comes_back() {
    let inside = |w: Area| WORK.iter().any(|m| w.x >= m.x && w.y >= m.y && w.right() <= m.right() && w.bottom() <= m.bottom());
    for w in [a(9000, 50, 600, 500), a(-590, 20, 600, 400), a(100, 1030, 600, 400), a(100, -5000, 600, 400), a(2600, -20, 500, 500), a(50_000, 50_000, 9000, 9000)] {
        let r = reachable(w, &WORK, 1.0);
        assert!(inside(r), "{w:?} -> {r:?}");
        assert_eq!(reachable(r, &WORK, 1.0), r);
    }
    // The monitor it was on is gone
    assert_eq!(reachable(a(2700, 300, 600, 500), &WORK[..1], 1.0), a(1960, 300, 600, 500));
    assert_eq!(reachable(a(1, 2, 3, 4), &[], 1.0), a(1, 2, 3, 4));
}

#[test]
fn edges_stick() {
    assert_eq!(snap(a(8, 5, 600, 400), &WORK, 12), a(0, 0, 600, 400));
    assert_eq!(snap(a(1955, 645, 600, 400), &WORK, 12), a(1960, 640, 600, 400));
    assert_eq!(snap(a(30, 40, 600, 400), &WORK, 12), a(30, 40, 600, 400));
    assert_eq!(snap(a(2565, 300, 600, 400), &WORK, 12), a(2560, 300, 600, 400));
}

#[test]
fn edges_and_corners() {
    let at = |x, y| edge(x, y, 400, 300, 1.0);
    assert_eq!([at(0, 150), at(399, 150), at(200, 0), at(200, 299)], [Some(Edge::Left), Some(Edge::Right), Some(Edge::Top), Some(Edge::Bottom)]);
    assert_eq!([at(0, 0), at(10, 2), at(398, 10), at(2, 290), at(390, 298)], [Some(Edge::TopLeft), Some(Edge::TopLeft), Some(Edge::TopRight), Some(Edge::BottomLeft), Some(Edge::BottomRight)]);
    assert_eq!([at(10, 10), at(200, 150)], [None, None]);
    assert_eq!(edge(9, 300, 800, 600, 2.0), Some(Edge::Left));
}

#[test]
fn preset_sizes() {
    let right = a(1900, 20, 640, 500);
    let small = preset(Preset::Small, right, &WORK, 1.0);
    assert_eq!((small.right(), small.y, small.w), (right.right(), right.y, 300));
    assert_eq!(preset(Preset::Medium, preset(Preset::Large, right, &WORK, 1.0), &WORK, 1.0).right(), right.right());
    assert_eq!(preset(Preset::Full, a(2600, 0, 300, 300), &WORK, 1.0), WORK[1]);
    // Too large for the monitor: only as large as the monitor
    assert_eq!(preset(Preset::Large, a(2600, 0, 300, 300), &WORK, 1.5), a(2560, 0, 1080, 1110));
    assert_eq!(first(&WORK, 1.0), a(1924, 16, 620, 500));
}

#[test]
fn a_small_window_stands_next_to_its_cell() {
    let at = |cell: Area, below| { let r = beside(cell, (200, 150), 6, below, &WORK); (r.x, r.y) };
    assert_eq!(at(a(1000, 500, 100, 80), false), (794, 500));
    assert_eq!(at(a(1000, 500, 40, 30), true), (920, 536));
    // No room on the left, at the bottom, at the edges
    assert_eq!(at(a(100, 500, 100, 80), false), (206, 500));
    assert_eq!(at(a(1000, 950, 100, 80), false), (794, 890));
    assert_eq!(at(a(1000, 1000, 40, 30), true), (920, 844));
    assert_eq!(at(a(2, 300, 40, 30), true), (0, 336));
    // On the monitor of the cell
    assert_eq!(at(a(2570, 500, 100, 80), false), (2676, 500));
    assert_eq!(beside(a(10, 10, 50, 50), (5000, 5000), 6, true, &WORK), WORK[0]);
}
#[test]
fn a_window_grows_where_there_is_room() {
    let work = [Area { x: 0, y: 0, w: 1920, h: 1040 }];
    let at = |x, w| Area { x, y: 10, w, h: 500 };
    assert_eq!(grow(at(100, 620), 250, &work), (0, 250));
    // At the right edge to the left, so that the gap there stays
    assert_eq!(grow(at(1284, 620), 250, &work), (250, 0));
    // As far as there is room, and not at all when it fills the monitor
    assert_eq!(grow(at(100, 1700), 250, &work), (100, 120));
    assert_eq!(grow(at(0, 1920), 250, &work), (0, 0));
}
