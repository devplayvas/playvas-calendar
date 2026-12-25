//! What a theme draws on its sheet: shapes that are computed for every size of the calendar.
use crate::{layout::{Look, Rect}, theme::{Rgba, Theme, luminance, mix}};

/// What the sheet is painted with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ground { /// One colour
    Plain, /// From one colour over the second, which is at `middle`, to the third. Downwards, or `slant` to the lower right corner
    Shade { colors: [u32; 3], middle: f32, slant: bool }, /// A picture of the user, below the colour of the sheet
    Photo }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Art { None,
    // Over the whole sheet
    Stars, Aurora, Petals, Forest, Chalk, Blueprint, Squares, Lines, Dots, Fibres, Sunset, Flakes, Drifts, Waves, Blobs, Veins,
    // In the upper right corner
    Moon, Branch, Pixels, Tape, Ribbon,
    // Around it
    Wood, Glow, Screen, Holes, Bands, Press }
impl Art {
    /// Room that it needs around the days: above, at both sides and below, at 100%.
    pub const fn margin(self) -> [f32; 3] {
        match self { Art::Wood => [5.0, 5.0, 5.0], Art::Glow => [4.0, 4.0, 4.0], Art::Screen => [2.0, 2.0, 2.0], Art::Holes => [9.0, 0.0, 0.0], Art::Bands => [8.0, 0.0, 6.0], Art::Press => [6.0, 0.0, 0.0], Art::Pixels => [0.0, 0.0, 8.0], _ => [0.0; 3] }
    }
    /// Width of the upper right corner that it needs.
    pub const fn corner(self) -> f32 { match self { Art::Moon => 92.0, Art::Branch => 206.0, Art::Pixels => 160.0, Art::Tape => 132.0, Art::Ribbon => 78.0, _ => 0.0 } }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Seg { Move(f32, f32), Line(f32, f32), Curve([f32; 6]), /// Part of a circle to a point: x, y, radius, whether it is the longer one, clockwise
    Arc(f32, f32, f32, bool, bool), Close }
#[derive(Clone, PartialEq, Debug)]
pub enum Piece {
    /// `line` = 0 fills it.
    Path { d: Vec<Seg>, paint: Rgba, line: f32 },
    Oval { x: f32, y: f32, rx: f32, ry: f32, paint: Rgba, line: f32 },
    /// Without soft edges
    Box { rect: Rect, paint: Rgba },
    Ring { rect: Rect, radius: f32, paint: Rgba, line: f32 },
    /// A few colours that are stretched over the sheet and flow into each other.
    Haze { w: usize, h: usize, colors: Vec<Rgba> },
}
#[derive(Clone, Default, Debug)]
pub struct Drawing { /// Text can stand on these.
    pub behind: Vec<Piece>, /// No text of the days is on these, or they are as small as a dot.
    pub beside: Vec<Piece> }

/// The sheet in pixels: its size, the scale, the lower end of the header and the upper end of the days.
#[derive(Clone, Copy, Debug)]
pub struct Scene { pub w: f32, pub h: f32, pub s: f32, pub head: f32, pub grid: f32 }

/// Width that is kept free in the upper right corner of a sheet of this width.
pub fn corner(look: &Look, w: f32, s: f32) -> f32 { (look.corner * s).min(w * 0.36).round() }

fn rng(seed: u64) -> impl FnMut() -> f32 { let mut q = seed; move || { q = q * 16807 % 2147483647; q as f32 / 2147483647.0 } }

/// Collects a path that is turned, made larger and moved.
struct Pen { d: Vec<Seg>, x: f32, y: f32, k: f32, turn: (f32, f32) }
impl Pen {
    fn new() -> Pen { Pen { d: Vec::new(), x: 0.0, y: 0.0, k: 1.0, turn: (1.0, 0.0) } }
    fn at(&mut self, x: f32, y: f32, k: f32, degrees: f32) -> &mut Pen { let a = degrees.to_radians(); (self.x, self.y, self.k, self.turn) = (x, y, k, (a.cos(), a.sin())); self }
    fn p(&self, x: f32, y: f32) -> (f32, f32) { let (c, s) = self.turn; (self.x + (x * c - y * s) * self.k, self.y + (x * s + y * c) * self.k) }
    fn m(&mut self, x: f32, y: f32) -> &mut Pen { let p = self.p(x, y); self.d.push(Seg::Move(p.0, p.1)); self }
    fn l(&mut self, x: f32, y: f32) -> &mut Pen { let p = self.p(x, y); self.d.push(Seg::Line(p.0, p.1)); self }
    fn c(&mut self, v: [f32; 6]) -> &mut Pen { let (a, b, c) = (self.p(v[0], v[1]), self.p(v[2], v[3]), self.p(v[4], v[5])); self.d.push(Seg::Curve([a.0, a.1, b.0, b.1, c.0, c.1])); self }
    /// A curve with one point in the middle, from the end of the last one.
    fn q(&mut self, from: (f32, f32), by: (f32, f32), to: (f32, f32)) -> &mut Pen {
        let t = |a: f32, b: f32| a + (b - a) * 2.0 / 3.0;
        self.c([t(from.0, by.0), t(from.1, by.1), t(to.0, by.0), t(to.1, by.1), to.0, to.1])
    }
    fn arc(&mut self, x: f32, y: f32, r: f32, long: bool, clockwise: bool) -> &mut Pen { let p = self.p(x, y); self.d.push(Seg::Arc(p.0, p.1, r * self.k, long, clockwise)); self }
    fn z(&mut self) -> &mut Pen { self.d.push(Seg::Close); self }
    fn done(self, paint: Rgba, line: f32) -> Piece { Piece::Path { d: self.d, paint, line } }
}
fn flower(p: &mut Pen, x: f32, y: f32, k: f32, turn: f32) {
    for i in 0..5 { p.at(x, y, k, turn + i as f32 * 72.0).m(0.0, 0.0).c([-6.0, -4.0, -6.0, -12.0, -2.0, -15.0]).l(0.0, -13.0).l(2.0, -15.0).c([6.0, -12.0, 6.0, -4.0, 0.0, 0.0]).z(); }
}
fn flake(p: &mut Pen, x: f32, y: f32, k: f32) {
    for i in 0..6 { p.at(x, y, k, i as f32 * 60.0).m(0.0, 0.0).l(0.0, -11.0).m(0.0, -7.0).l(3.0, -10.0).m(0.0, -7.0).l(-3.0, -10.0); }
}
fn squares(p: &mut Pen, e: &Scene, step: f32) {
    for i in 1..(e.w / step).ceil() as usize { let x = (i as f32 * step).round() + 0.5; p.m(x, 0.0).l(x, e.h); }
    for i in 1..(e.h / step).ceil() as usize { let y = (i as f32 * step).round() + 0.5; p.m(0.0, y).l(e.w, y); }
}
fn haze(e: &Scene, color: impl Fn(f32, f32) -> Rgba) -> Piece {
    let (w, h) = if e.w > e.h { (64, 48) } else { (48, 64) };
    Piece::Haze { w, h, colors: (0..w * h).map(|i| color((i % w) as f32 / (w - 1) as f32, (i / w) as f32 / (h - 1) as f32)).collect() }
}

/// Everything that a theme draws on a sheet.
pub fn drawing(t: &Theme, e: &Scene) -> Drawing { let mut d = Drawing::default(); for a in t.art { draw(a, t, e, &mut d) } d }

fn draw(art: Art, t: &Theme, e: &Scene, out: &mut Drawing) {
    let Scene { w, h, s, head, grid } = *e;
    let dark = t.dark();
    let rest = h - grid;
    // As large as the header and the width allow
    let k = |tall: f32| (head / tall).min(w * 0.36 / art.corner().max(1.0)).min(s);
    let bar = |out: &mut Vec<Piece>, x: f32, y: f32, w: f32, h: f32, paint: Rgba| out.push(Piece::Box { rect: Rect { x, y, w, h }, paint });
    match art {
        Art::None => {}
        Art::Stars => {
            let mut r = rng(7);
            let ink = if dark { 0xffffff } else { t.accent };
            for _ in 0..46 { let (x, y, k, a) = (w * 0.36 + r() * w * 0.62, r() * head, 0.5 + r() * 1.1, 0.22 + r() * 0.5); out.beside.push(Piece::Oval { x, y, rx: k * s, ry: k * s, paint: (ink, if dark { a } else { a * 0.5 }), line: 0.0 }) }
            for a in [0.09, 0.13, 0.18] { let mut p = Pen::new(); for _ in 0..18 { let (x, y) = (r() * w, grid + r() * rest); p.at(x, y, s, 0.0).m(-0.8, 0.0).arc(0.8, 0.0, 0.8, false, true).arc(-0.8, 0.0, 0.8, false, true).z(); } out.beside.push(p.done((ink, a), 0.0)) }
        }
        Art::Moon => {
            let k = k(46.0);
            let mut p = Pen::new();
            p.at(w - 60.0 * k, head * 0.5, k, 0.0).m(13.68, 6.16).arc(-1.38, -14.94, 15.0, true, true).arc(13.68, 6.16, 13.0, false, false).z();
            out.beside.push(p.done((0xffe9a8, 1.0), 0.0));
        }
        Art::Aurora => out.behind.push(haze(e, |x, y| {
            let near = |middle: f32, wide: f32| (-((y - middle) / wide).powi(2)).exp();
            let green = near(0.36 - 0.22 * x + 0.10 * (x * 7.0).sin(), 0.13 + 0.04 * (x * 5.0 + 1.0).cos()) * (0.65 + 0.35 * (x * 9.0 + 0.6).sin()) * 0.24;
            let violet = near(0.12 + 0.24 * x + 0.07 * (x * 6.0 + 2.0).sin(), 0.11) * ((x - 0.2) * 1.6).clamp(0.0, 1.0) * 0.26;
            let a = green + violet;
            (mix(0x35d9a0, 0x8a5cf0, violet / a.max(0.001)), a)
        })),
        Art::Branch => {
            let k = k(64.0);
            let at = |x: f32, y: f32| (w + x * k, y * k);
            let mut p = Pen::new();
            p.at(w, 0.0, k, 0.0).m(5.0, 4.0).c([-70.0, 14.0, -110.0, 30.0, -190.0, 20.0]).m(-80.0, 15.0).c([-100.0, 34.0, -96.0, 40.0, -120.0, 46.0]);
            out.beside.push(p.done((0x8d5b57, 1.0), 2.5 * k));
            let all = [(-20.0, 14.0, 1.0, 10.0), (-58.0, 20.0, 1.0, 40.0), (-96.0, 24.0, 1.1, 5.0), (-122.0, 45.0, 0.9, 25.0), (-150.0, 22.0, 0.95, 60.0), (-186.0, 20.0, 0.8, 10.0)];
            let mut p = Pen::new();
            for (x, y, size, turn) in all { let (x, y) = at(x, y); flower(&mut p, x, y, size * k, turn) }
            out.beside.push(p.done((0xf6a5bd, 1.0), 0.0));
            for (x, y, size, _) in all { let (x, y) = at(x, y); out.beside.push(Piece::Oval { x, y, rx: 2.2 * size * k, ry: 2.2 * size * k, paint: (0xd9577f, 1.0), line: 0.0 }) }
        }
        Art::Petals => {
            let mut r = rng(5);
            let mut p = Pen::new();
            for i in 0..15 { let (x, y) = (((i * 3 % 7) as f32 + 0.45 + r() * 0.4) * w / 7.0, grid + ((i % 5) as f32 + 0.8 + r() * 0.1) * rest / 5.0); flower(&mut p, x, y, (0.35 + r() * 0.25) * s, r() * 90.0) }
            out.behind.push(p.done((0xf6a5bd, if dark { 0.2 } else { 0.32 }), 0.0));
        }
        Art::Forest => {
            let mut r = rng(9);
            for (n, from, low, more, color) in [(22, 0.0, 34.0, 46.0, 0xa9c49f), (18, 10.0, 20.0, 30.0, 0x86aa80)] {
                let mut p = Pen::new();
                for i in 0..n {
                    let tall = low + r() * more;
                    p.at(i as f32 * w / (n - 1) as f32 + from * s, h + 4.0 * s, tall * s, 0.0).m(0.0, -1.0).l(0.3, -0.55).l(0.16, -0.55).l(0.42, -0.15).l(0.05, -0.15).l(0.05, 0.0).l(-0.05, 0.0).l(-0.05, -0.15).l(-0.42, -0.15).l(-0.16, -0.55).l(-0.3, -0.55).z();
                }
                out.behind.push(p.done((color, 0.24), 0.0));
            }
        }
        Art::Chalk => {
            let mut r = rng(3);
            let spots: Vec<[f32; 5]> = (0..7).map(|_| [r(), r(), 0.10 + r() * 0.14, 0.03 + r() * 0.05, (r() - 0.5) * 0.8]).collect();
            out.behind.push(haze(e, |x, y| (0xffffff, spots.iter().map(|[a, b, wide, tall, lean]| { let (dx, dy) = (x - a, y - b + (x - a) * lean * 0.3); (-(dx / wide).powi(2) - (dy / tall).powi(2)).exp() * 0.05 }).sum::<f32>().min(0.045))));
        }
        Art::Blueprint => {
            let mut p = Pen::new();
            squares(&mut p, e, 12.0 * s);
            out.behind.push(p.done((0xffffff, 0.05), s.round().max(1.0)));
            let mut p = Pen::new();
            let far = (4.0 * s, 16.0 * s);
            for (x, y, dx, dy) in [(far.0, far.0, 1.0, 1.0), (w - far.0, far.0, -1.0, 1.0), (far.0, h - far.0, 1.0, -1.0), (w - far.0, h - far.0, -1.0, -1.0)] { p.m(x + far.1 * dx, y).l(x, y).l(x, y + far.1 * dy); }
            out.beside.push(p.done((0xffffff, 0.8), 1.3 * s));
        }
        Art::Squares => {
            let mut p = Pen::new();
            squares(&mut p, e, 14.0 * s);
            out.behind.push(p.done((if dark { 0xffffff } else { 0x8fb6d8 }, if dark { 0.07 } else { 0.22 }), s.round().max(1.0)));
        }
        Art::Lines => {
            let mut p = Pen::new();
            let step = 18.0 * s;
            for i in 1..(h / step).ceil() as usize { let y = (i as f32 * step).round() + 0.5; p.m(0.0, y).l(w, y); }
            out.behind.push(p.done((if dark { 0xffffff } else { t.accent }, if dark { 0.08 } else { 0.13 }), s.round().max(1.0)));
        }
        Art::Dots => {
            let mut r = rng(17);
            for color in if dark { [0xffffff; 4] } else { [0xff9ebc, 0x9cc8ff, 0xffd98a, 0xb9a4f2] } {
                let mut p = Pen::new();
                for _ in 0..12 { let k = (3.0 + r() * 8.0) * s; p.at(r() * w, r() * h, k, 0.0).m(-1.0, 0.0).arc(1.0, 0.0, 1.0, false, true).arc(-1.0, 0.0, 1.0, false, true).z(); }
                out.behind.push(p.done((color, if dark { 0.06 } else { 0.34 }), 0.0));
            }
        }
        Art::Holes => {
            let step = 34.0 * s;
            let n = ((w - 40.0 * s) / step).floor().max(0.0);
            let from = (w - n * step) / 2.0;
            for i in 0..=n as usize { for (paint, line) in [((0xd8dce0, 1.0), 0.0), ((0xb7bdc3, 1.0), s)] { out.beside.push(Piece::Oval { x: from + i as f32 * step, y: 5.0 * s, rx: 2.6 * s, ry: 2.6 * s, paint, line }) } }
        }
        Art::Fibres => {
            let mut r = rng(31);
            for color in [0x8a6236, 0xefd3a8] {
                let mut p = Pen::new();
                for _ in 0..130 { let (x, y) = (r() * w, r() * h); p.m(x, y).l(x + (r() * 10.0 - 5.0) * s, y + (r() * 4.0 - 2.0) * s); }
                out.behind.push(p.done((color, if color == 0xefd3a8 { 0.4 } else { 0.1 }), 0.9 * s));
            }
        }
        Art::Tape => {
            let k = k(40.0);
            let mut p = Pen::new();
            p.at(w - 122.0 * k, 2.0 * k, k, -4.0).m(0.0, -8.0).l(112.0, -8.0).l(112.0, 16.0).l(0.0, 16.0).z();
            out.beside.push(p.done((0xf3efe0, 0.8), 0.0));
            let mut p = Pen::new();
            for i in 0..5 { let x = 12.0 + i as f32 * 22.0; p.at(w - 122.0 * k, 2.0 * k, k, -4.0).m(x, -8.0).l(x + 5.0, -8.0).l(x - 5.0, 16.0).l(x - 10.0, 16.0).z(); }
            out.beside.push(p.done((0xc94f3d, 0.5), 0.0));
        }
        Art::Ribbon => {
            let k = k(50.0);
            let (x, y) = (w - 40.0 * k, 17.0 * k);
            let color = t.accent;
            let mut p = Pen::new();
            for side in [-1.0, 1.0] { p.at(x, y, k, 0.0).m(0.0, 2.0).l(side * 15.0, 26.0).l(side * 9.0, 23.0).l(side * 5.0, 28.0).l(0.0, 6.0).z(); }
            out.beside.push(p.done((mix(color, 0, 0.18), 1.0), 0.0));
            let mut p = Pen::new();
            for side in [-1.0, 1.0] { p.at(x, y, k, 0.0).m(0.0, 0.0).c([side * 8.0, -14.0, side * 26.0, -14.0, side * 24.0, 0.0]).c([side * 26.0, 13.0, side * 8.0, 11.0, 0.0, 0.0]).z(); }
            out.beside.push(p.done((color, 1.0), 0.0));
            out.beside.push(Piece::Oval { x, y, rx: 4.5 * k, ry: 5.0 * k, paint: (mix(color, 0, 0.25), 1.0), line: 0.0 });
        }
        Art::Sunset => {
            for (r, color, a) in [(0.2, 0xffb36b, 0.05), (0.13, 0xffd08a, 0.05)] { let r = h.min(w) * r; out.behind.push(Piece::Oval { x: w * 0.8, y: h * 0.9, rx: r, ry: r, paint: (color, a), line: 0.0 }) }
            let hill = |a: f32, up: f32, half: f32, b: f32| { let mut p = Pen::new(); let (x, y) = (w * half, h * a); p.m(0.0, y).q((0.0, y), (x / 2.0, h * up), (x, y)).q((x, y), (x * 1.5, h * (a * 2.0 - up)), (w, h * b)).l(w, h).l(0.0, h).z(); p };
            out.behind.push(hill(0.92, 0.82, 0.42, 0.88).done((0x4a2246, 0.7), 0.0));
            out.behind.push(hill(0.97, 0.9, 0.6, 0.95).done((0x241433, 0.75), 0.0));
        }
        Art::Flakes => {
            let mut r = rng(13);
            let mut p = Pen::new();
            for i in 0..13 { let (x, y) = (w * 0.42 + i as f32 * w * 0.046, head * (0.2 + r() * 0.65)); flake(&mut p, x, y, (0.4 + r() * 0.6) * s) }
            let mut low = Pen::new();
            for i in 0..14 { let (x, y) = (((i * 3 % 7) as f32 + 0.45 + r() * 0.4) * w / 7.0, grid + ((i % 4) as f32 + 0.8 + r() * 0.1) * rest / 5.0); flake(&mut low, x, y, (0.4 + r() * 0.3) * s) }
            // White on a light sheet, where it is behind dark letters
            let a = if dark { [0.35, 0.16] } else { [0.9, 0.75] };
            (if dark { &mut out.beside } else { &mut out.behind }).push(p.done((0xffffff, a[0]), 1.1 * s));
            out.behind.push(low.done((0xffffff, a[1]), 0.9 * s));
        }
        Art::Drifts => {
            let y = |up: f32| h - up * s;
            let mut p = Pen::new();
            p.m(0.0, y(14.0)).q((0.0, y(14.0)), (w * 0.17, y(30.0)), (w * 0.34, y(14.0))).q((w * 0.34, y(14.0)), (w * 0.52, y(-2.0)), (w * 0.7, y(16.0))).q((w * 0.7, y(16.0)), (w * 0.88, y(34.0)), (w, y(20.0))).l(w, h).l(0.0, h).z();
            out.behind.push(p.done((0xffffff, 0.9), 0.0));
        }
        Art::Waves => {
            for (i, (at, a)) in [(0.74, 0.12), (0.83, 0.12), (0.92, 0.12)].into_iter().enumerate() {
                let mut p = Pen::new();
                let (step, y, up) = (w / 12.0, h * at, if i % 2 == 0 { 8.0 } else { -8.0 } * s);
                p.m(0.0, y);
                for i in 0..12 { let x = i as f32 * step; p.q((x, y), (x + step / 2.0, y + up), (x + step, y)); }
                p.l(w, h).l(0.0, h).z();
                out.behind.push(p.done((if dark { t.accent } else { mix(t.accent, 0xffffff, 0.35) }, if dark { a * 0.4 } else { a }), 0.0));
            }
        }
        Art::Blobs => {
            let k = w.min(h * 1.2) / 610.0;
            for (x, y, r, color) in [(0.1, 0.12, 110.0, 0xffd9e6), (0.9, 0.3, 140.0, 0xd3e8ff), (0.4, 0.95, 150.0, 0xd8f5e3)] { out.behind.push(Piece::Oval { x: w * x, y: h * y, rx: r * k, ry: r * k, paint: (color, 0.8), line: 0.0 }) }
        }
        Art::Veins => {
            let first = |by: f32| { let mut p = Pen::new(); p.m(w * 0.36, -8.0 * s + by).c([w * 0.5, 46.0 * s + by, w * 0.7, 4.0 * s + by, w + 10.0, 40.0 * s + by]); p };
            // Several lines, each wider and lighter, for soft edges
            for (line, a) in [(18.0, 0.04), (13.0, 0.05), (8.0, 0.07), (4.0, 0.07)] { out.behind.push(first(0.0).done((0x8f8b86, a), line * s)) }
            for (line, a) in [(26.0, 0.025), (18.0, 0.03), (10.0, 0.04)] {
                let mut p = Pen::new();
                p.m(-10.0, h * 0.5).c([w * 0.3, h * 0.7, w * 0.6, h * 0.45, w + 10.0, h * 0.8]);
                out.behind.push(p.done((0xa5a19b, a), line * s));
            }
            out.beside.push(first(2.0 * s).done((0xc39a45, 0.8), 1.3 * s));
        }
        Art::Pixels => {
            let (k, mut r) = (k(44.0), rng(21));
            let u = (4.0 * k).round().max(1.0);
            for _ in 0..22 { let (x, y, a) = (((w * 0.4 + r() * w * 0.6) / u).floor() * u, (r() * head / u).floor() * u, 0.12 + r() * 0.25); bar(&mut out.beside, x, y, u.min(w - x), u, (0xffffff, a)) }
            let mut sprite = |x: f32, y: f32, rows: &[&str], color: u32| for (j, row) in rows.iter().enumerate() { for (i, c) in row.chars().enumerate() { if c == '#' { bar(&mut out.beside, x + i as f32 * u, y + j as f32 * u, u, u, (color, 1.0)) } } };
            sprite((w - 14.0 * u).round(), (head / 2.0 - 3.0 * u).round(), &["..###.", ".##...", "##....", "##....", ".##...", "..###."], 0xffe27a);
            sprite((w - 36.0 * u).round(), (head / 2.0).round(), &["..##....", ".####.##", "########"], 0x8f9be8);
            let g = (4.0 * s).round();
            for i in 0..(w / (g * 8.0)).ceil() as usize { let x = i as f32 * g * 8.0; bar(&mut out.beside, x, h - g * 2.0, (g * 4.0).min(w - x), g, (0x3f9a5a, 1.0)) }
            bar(&mut out.beside, 0.0, h - g, w, g, (0x2f7a48, 1.0));
        }
        Art::Wood => { let line = 5.0 * s; out.beside.push(Piece::Ring { rect: Rect { x: line / 2.0, y: line / 2.0, w: w - line, h: h - line }, radius: 3.0 * s, paint: (0xa8784a, 1.0), line }) }
        Art::Glow => {
            let ring = |line: f32, paint: Rgba| Piece::Ring { rect: Rect { x: 3.0 * s, y: 3.0 * s, w: w - 6.0 * s, h: h - 6.0 * s }, radius: 7.0 * s, paint, line: line * s };
            let color = if t.accent == 0x42e8ff { (0xff3fb4, 0xff8fd4) } else { (t.accent, mix(t.accent, 0xffffff, 0.35)) };
            for (line, a) in [(15.0, 0.06), (11.0, 0.10), (8.0, 0.14), (5.0, 0.2)] { out.beside.push(ring(line, (color.0, a))) }
            out.beside.push(ring(1.5, (color.1, 1.0)));
        }
        Art::Screen => {
            let mut p = Pen::new();
            let step = (4.0 * s).round();
            for i in 1..(h / step).ceil() as usize { let y = i as f32 * step + 0.5; p.m(0.0, y).l(w, y); }
            out.behind.push(p.done((0, 0.26), s.round().max(1.0)));
            out.beside.push(Piece::Ring { rect: Rect { x: s, y: s, w: w - 2.0 * s, h: h - 2.0 * s }, radius: 6.0 * s, paint: (0x3f8f66, 1.0), line: 2.0 * s });
        }
        Art::Bands => {
            let (step, tall) = ((26.0 * s).round(), (6.0 * s).round());
            for i in 0..(w / step).ceil() as usize {
                let x = i as f32 * step;
                bar(&mut out.beside, x, 0.0, step.min(w - x), tall, ([0x1f6a55, 0xb3241b, 0x24528f, 0xd59a2b][i % 4], 1.0));
                bar(&mut out.beside, x, h - tall, step.min(w - x), tall, ([0x24528f, 0xd59a2b, 0x1f6a55, 0xb3241b][i % 4], 1.0));
                if x + step <= w { out.beside.push(Piece::Oval { x: x + step / 2.0, y: tall / 2.0, rx: 2.0 * s, ry: 2.0 * s, paint: (0xf4ecd8, 1.0), line: 0.0 }) }
            }
            bar(&mut out.beside, 0.0, tall, w, (1.4 * s).round().max(1.0), (0x232018, 1.0));
        }
        Art::Press => {
            let (side, one) = ((10.0 * s).round(), s.round().max(1.0));
            if w > side * 4.0 { for (y, tall) in [((3.0 * s).round(), one * 3.0), (head - one * 5.0, one), (head - one * 3.0, one)] { bar(&mut out.beside, side, y, w - side * 2.0, tall, (t.ink, 1.0)) } }
        }
    }
}

/// The darkest and the lightest colour that text of a theme can stand on, without the desktop.
pub fn ends(t: &Theme) -> (u32, u32) {
    let first = match t.ground { Ground::Shade { colors, .. } => colors.to_vec(), _ => vec![t.sheet.0] };
    let by = |a: &&u32, b: &&u32| luminance(**a).total_cmp(&luminance(**b));
    let (mut low, mut high) = (*first.iter().min_by(by).expect("three colours"), *first.iter().max_by(by).expect("three colours"));
    let mut seen: Vec<Rgba> = Vec::new();
    for p in drawing(t, &Scene { w: 1000.0, h: 700.0, s: 1.0, head: 50.0, grid: 72.0 }).behind {
        // Of a haze its strongest colours
        let paints = match p { Piece::Haze { colors, .. } => { let most = colors.iter().map(|c| c.1).fold(0.0, f32::max); colors.into_iter().filter(|c| c.1 > most * 0.9).step_by(7).map(|c| (c.0, c.1)).collect() } Piece::Path { paint, .. } | Piece::Oval { paint, .. } | Piece::Box { paint, .. } | Piece::Ring { paint, .. } => vec![paint] };
        let (from, to) = (low, high);
        for paint in paints {
            if seen.contains(&paint) { continue }
            seen.push(paint);
            for c in [mix(from, paint.0, paint.1), mix(to, paint.0, paint.1)] {
                if luminance(c) < luminance(low) { low = c }
                if luminance(c) > luminance(high) { high = c }
            }
        }
    }
    if t.look.cards { let (c, a) = t.card(); high = mix(high, c, a) }
    (low, high)
}
