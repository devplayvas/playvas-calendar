use playvas_calendar_core::{art::{self, Art, Piece, Scene, Seg, drawing}, theme::{SHOWN, KIND, THEMES, luminance}};

/// The darkest and the lightest colour of a theme are written down, as every drawing would have to be computed to find them.
#[test]
fn the_ends_of_every_theme_are_those_of_its_drawings() {
    let mut bad = Vec::new();
    for t in THEMES.iter().filter(|t| t.ends.is_some()) {
        let e = art::ends(t);
        if t.ends != Some(e) { bad.push(format!("{}|{:#08x}, {:#08x}", t.name, e.0, e.1)) }
        assert!(luminance(e.0) <= luminance(e.1));
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn drawings_stay_on_the_sheet_at_every_size() {
    for t in &THEMES { for (w, h, s, head) in [(180.0, 140.0, 1.0, 28.0), (430.0, 300.0, 1.0, 36.0), (1040.0, 740.0, 1.5, 70.0), (300.0, 1400.0, 1.0, 36.0), (3840.0, 2160.0, 2.0, 100.0)] {
        let d = drawing(t, &Scene { w, h, s, head, grid: head + 20.0 * s });
        let near = |x: f32, y: f32| x.is_finite() && y.is_finite() && x > -w * 0.3 - 60.0 * s && x < w * 1.3 + 60.0 * s && y > -h * 0.3 - 60.0 * s && y < h * 1.3 + 120.0 * s;
        for p in d.behind.iter().chain(&d.beside) { match p {
            Piece::Path { d, paint, line } => {
                assert!(!d.is_empty() && matches!(d[0], Seg::Move(..)) && paint.1 > 0.0 && *line >= 0.0, "{}", t.name);
                for s in d { let (x, y) = match s { Seg::Move(x, y) | Seg::Line(x, y) | Seg::Arc(x, y, ..) => (*x, *y), Seg::Curve(v) => (v[4], v[5]), Seg::Close => continue }; assert!(near(x, y), "{} {w} {h} {s:?}", t.name) }
            }
            Piece::Oval { x, y, rx, ry, .. } => assert!(near(*x, *y) && *rx > 0.0 && *ry > 0.0, "{}", t.name),
            Piece::Box { rect, .. } | Piece::Ring { rect, .. } => assert!(rect.w > 0.0 && rect.h > 0.0 && rect.x >= 0.0 && rect.y >= 0.0 && rect.right() <= w + 0.5 && rect.bottom() <= h + 0.5, "{} {rect:?} {w} {h}", t.name),
            Piece::Haze { w, h, colors } => assert!(colors.len() == w * h && colors.iter().all(|c| (0.0..=1.0).contains(&c.1)), "{}", t.name),
        } }
    } }
}

#[test]
fn every_theme_is_shown_once_and_has_a_kind() {
    let mut all = SHOWN.to_vec();
    all.sort_unstable();
    assert!(all.into_iter().eq(0..THEMES.len()) && KIND.iter().all(|k| (1..=5).contains(k)));
    for (i, t) in THEMES.iter().enumerate() { assert!(THEMES[i + 1..].iter().all(|o| o.name != t.name)) }
    // What stands in a corner or around the sheet has its room
    for t in &THEMES { for a in t.art { assert!(a == Art::None || (t.look.corner >= a.corner() && (0..3).all(|i| t.look.margin[i] >= a.margin()[i])), "{}", t.name) } }
}
