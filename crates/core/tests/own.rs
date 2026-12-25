use playvas_calendar_core::{own::*, theme::*, tone::Seen};

fn random() -> impl FnMut(u32) -> u32 { let mut q = 1u64; move |n| { q = q.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((q >> 33) % n as u64) as u32 } }
fn any(r: &mut impl FnMut(u32) -> u32) -> Own {
    let (dark, light) = (r(0x1000000), r(0x1000000));
    let (dark, light) = if luminance(dark) < luminance(light) { (dark, light) } else { (light, dark) };
    let photo = (r(3) == 0).then(|| ("0123456789abcdef0123456789abcdef.jpg".to_string(), Seen { light: r(101) as f32 / 100.0, chroma: r(30) as f32 / 100.0, hue: r(360) as f32, vivid: r(360) as f32, ends: (dark, light) }));
    Own { base: BASES[r(3) as usize].0, colors: [r(0x1000000), r(0x1000000)], photo, pattern: PATTERNS[r(8) as usize].0, cells: CELLS[r(3) as usize].0, radius: r(ROUND + 1), opacity: 0,
        ink: (r(2) == 0).then(|| r(0x1000000)), accent: r(0x1000000), today: MARKED[r(5) as usize].0, decor: DECORS[r(5) as usize].0 }
}

/// Whatever is chosen, everything can be read, and days off are red.
#[test]
fn whatever_is_chosen_can_be_read() {
    let mut r = random();
    let all: Vec<Own> = (0..3000).map(|_| any(&mut r)).chain((0..STARTS.len()).map(|n| start(n, None))).collect();
    std::thread::scope(|s| for part in all.chunks(500) { s.spawn(move || for o in part {
        let photo = o.picture().map(|p| p.1);
        let t = o.dressed(None, false);
        for back in photo.map_or([0, 0xffffff], |s| [s.ends.0, s.ends.1]) { for (name, v, least) in contrasts(&t, back) { assert!(v >= least, "{name} {v:.2} < {least} {o:?}") } }
        assert!(reddish(t.red) && !reddish(t.blue), "{:06x} {o:?}", t.red);
        assert!(photo.is_none() || t.sheet.1 >= 0.3);
        assert_eq!(o.dressed(None, true).sheet.1, 1.0);
    }); });
}
#[test]
fn colours_that_can_be_read_stay_as_they_were_chosen() {
    let o = Own { base: Base::Two, colors: [0xfff6f8, 0xfdecf0], accent: 0xa81e52, ink: Some(0x40252d), ..Own::default() };
    let t = o.theme();
    assert_eq!((t.ink, t.accent, t.ground), (0x40252d, 0xa81e52, playvas_calendar_core::art::Ground::Shade { colors: [0xfff6f8, mix(0xfff6f8, 0xfdecf0, 0.5), 0xfdecf0], middle: 0.5, slant: true }));
    assert_eq!(Own { colors: [0x101820; 2], ink: Some(0xffffff), ..Own::default() }.theme().ink, 0xffffff);
}
#[test]
fn what_is_stored_comes_back() {
    let mut r = random();
    for _ in 0..500 { let o = any(&mut r); assert_eq!(Own::read(&o.write()), o) }
    for text in ["", ";;=;", "base=;first=zz;radius=-4;opacity=7;ink=1234567;photo=../../x.jpg;seen=NaN,inf,1,2,0,0", "photo=0123456789abcdef0123456789abcdef.jpg;seen=2,0,0,0,000000,ffffff", "radius=4000000000"] {
        let o = Own::read(text);
        assert!(o.photo.is_none() && o.radius <= ROUND && o.opacity == 0 && o.ink.is_none(), "{o:?}");
    }
    assert!(!is_photo("..\\0123456789abcdef0123456789abc.jpg") && !is_photo("0123456789ABCDEF0123456789abcdef.jpg"));
}
#[test]
fn a_theme_travels_in_a_file() {
    let mut r = random();
    for _ in 0..200 {
        let o = any(&mut r);
        let picture = [0xff, 0xd8, b'\n', b'\n', 0, 7];
        let bytes = pack("살구 솜사탕 = 1", &o, o.photo.is_some().then_some(&picture));
        let (name, back, rest) = unpack(&bytes).unwrap();
        assert_eq!(name, "살구 솜사탕 = 1");
        if o.photo.is_some() { assert_eq!((back, rest), (o, &picture[..])) } else { assert!(back.photo.is_none() && back.base != Base::Photo && rest.is_empty()) }
    }
    for bytes in [&b""[..], b"\n\n", b"playvas-calendar-theme 1\nname=a\n\n", b"playvas-calendar-theme 2\nvalue=\n\n", b"PK\x03\x04\n\n"] { assert!(unpack(bytes).is_none()) }
    assert_eq!(name("  a\u{0}\nb \t"), "ab");
}

#[test]
fn a_picture_can_be_seen_through_the_sheet() {
    for (light, hue, ends) in [(0.8, 40.0, (0xbe8cc8, 0xfff0be)), (0.45, 140.0, (0x0a1408, 0xc8dcb0)), (0.9, 230.0, (0x8090a0, 0xffffff)), (0.25, 270.0, (0x000005, 0xffe0a0)), (0.6, 200.0, (0, 0xffffff))] {
        let o = Own { base: Base::Photo, photo: Some(("0123456789abcdef0123456789abcdef.jpg".into(), Seen { light, chroma: 0.06, hue, vivid: hue, ends })), ..Own::default() };
        assert!(o.dressed(None, false).sheet.1 < 0.8, "{light} {hue}");
    }
}
