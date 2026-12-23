use playvas_calendar_core::{date::*, lunar};

fn d(y: i32, m: u32, k: u32) -> Date { Date::new(y, m, k).unwrap() }
fn text(date: Date) -> String { lunar::of(date).map_or("-".into(), |l| l.to_string()) }

/// Solar terms published by the Korea Astronomy and Space Science Institute (month * 100 + day).
const TERMS: [(i32, [u32; 24]); 8] = [
    (2021, [105, 120, 203, 218, 305, 320, 404, 420, 505, 521, 605, 621, 707, 722, 807, 823, 907, 923, 1008, 1023, 1107, 1122, 1207, 1222]),
    (2022, [105, 120, 204, 219, 305, 321, 405, 420, 505, 521, 606, 621, 707, 723, 807, 823, 908, 923, 1008, 1023, 1107, 1122, 1207, 1222]),
    (2023, [106, 120, 204, 219, 306, 321, 405, 420, 506, 521, 606, 621, 707, 723, 808, 823, 908, 923, 1008, 1024, 1108, 1122, 1207, 1222]),
    (2024, [106, 120, 204, 219, 305, 320, 404, 419, 505, 520, 605, 621, 706, 722, 807, 822, 907, 922, 1008, 1023, 1107, 1122, 1207, 1221]),
    (2025, [105, 120, 203, 218, 305, 320, 404, 420, 505, 521, 605, 621, 707, 722, 807, 823, 907, 923, 1008, 1023, 1107, 1122, 1207, 1222]),
    (2026, [105, 120, 204, 219, 305, 320, 405, 420, 505, 521, 606, 621, 707, 723, 807, 823, 907, 923, 1008, 1023, 1107, 1122, 1207, 1222]),
    (2027, [105, 120, 204, 219, 306, 321, 405, 420, 506, 521, 606, 621, 707, 723, 808, 823, 908, 923, 1008, 1024, 1108, 1122, 1207, 1222]),
    (2028, [106, 120, 204, 219, 305, 320, 404, 419, 505, 520, 605, 621, 706, 722, 807, 822, 907, 922, 1008, 1023, 1107, 1122, 1206, 1221]),
];
/// First days of the ordinary lunar months 1 to 12 from the same source. It prints 2021 instead of 2022 for the last month of 2021.
const MONTHS: [(i32, [(i32, u32, u32); 12]); 8] = [
    (2021, [(2021, 2, 12), (2021, 3, 13), (2021, 4, 12), (2021, 5, 12), (2021, 6, 10), (2021, 7, 10), (2021, 8, 8), (2021, 9, 7), (2021, 10, 6), (2021, 11, 5), (2021, 12, 4), (2022, 1, 3)]),
    (2022, [(2022, 2, 1), (2022, 3, 3), (2022, 4, 1), (2022, 5, 1), (2022, 5, 30), (2022, 6, 29), (2022, 7, 29), (2022, 8, 27), (2022, 9, 26), (2022, 10, 25), (2022, 11, 24), (2022, 12, 23)]),
    (2023, [(2023, 1, 22), (2023, 2, 20), (2023, 4, 20), (2023, 5, 20), (2023, 6, 18), (2023, 7, 18), (2023, 8, 16), (2023, 9, 15), (2023, 10, 15), (2023, 11, 13), (2023, 12, 13), (2024, 1, 11)]),
    (2024, [(2024, 2, 10), (2024, 3, 10), (2024, 4, 9), (2024, 5, 8), (2024, 6, 6), (2024, 7, 6), (2024, 8, 4), (2024, 9, 3), (2024, 10, 3), (2024, 11, 1), (2024, 12, 1), (2024, 12, 31)]),
    (2025, [(2025, 1, 29), (2025, 2, 28), (2025, 3, 29), (2025, 4, 28), (2025, 5, 27), (2025, 6, 25), (2025, 8, 23), (2025, 9, 22), (2025, 10, 21), (2025, 11, 20), (2025, 12, 20), (2026, 1, 19)]),
    (2026, [(2026, 2, 17), (2026, 3, 19), (2026, 4, 17), (2026, 5, 17), (2026, 6, 15), (2026, 7, 14), (2026, 8, 13), (2026, 9, 11), (2026, 10, 11), (2026, 11, 9), (2026, 12, 9), (2027, 1, 8)]),
    (2027, [(2027, 2, 7), (2027, 3, 8), (2027, 4, 7), (2027, 5, 6), (2027, 6, 5), (2027, 7, 4), (2027, 8, 2), (2027, 9, 1), (2027, 9, 30), (2027, 10, 29), (2027, 11, 28), (2027, 12, 28)]),
    (2028, [(2028, 1, 27), (2028, 2, 25), (2028, 3, 26), (2028, 4, 25), (2028, 5, 24), (2028, 7, 22), (2028, 8, 20), (2028, 9, 19), (2028, 10, 18), (2028, 11, 16), (2028, 12, 16), (2029, 1, 15)]),
];
/// Seollal, Buddha's Birthday and Chuseok. A table based on the institute's data and the Korean calendar of ICU agree on every row.
const FEASTS: [(i32, (u32, u32), (u32, u32), (u32, u32)); 16] = [
    (2025, (1, 29), (5, 5), (10, 6)),
    (2026, (2, 17), (5, 24), (9, 25)),
    (2027, (2, 7), (5, 13), (9, 15)),
    (2028, (1, 27), (5, 2), (10, 3)),
    (2029, (2, 13), (5, 20), (9, 22)),
    (2030, (2, 3), (5, 9), (9, 12)),
    (2031, (1, 23), (5, 28), (10, 1)),
    (2032, (2, 11), (5, 16), (9, 19)),
    (2033, (1, 31), (5, 6), (9, 8)),
    (2034, (2, 19), (5, 25), (9, 27)),
    (2035, (2, 8), (5, 15), (9, 16)),
    (2036, (1, 28), (5, 3), (10, 4)),
    (2037, (2, 15), (5, 22), (9, 24)),
    (2038, (2, 4), (5, 11), (9, 13)),
    (2039, (1, 24), (4, 30), (10, 2)),
    (2040, (2, 12), (5, 18), (9, 21)),
];

#[test]
fn solar_terms_match_the_official_dates() {
    for (y, list) in TERMS {
        let mut found = Vec::new();
        for i in 0..366 {
            let date = d(y, 1, 1).add(i);
            if date.ymd().0 == y && let Some(name) = lunar::term(date) { found.push((date.month() * 100 + date.day(), name)) }
        }
        assert_eq!(found, list.into_iter().zip(lunar::TERM_NAMES).collect::<Vec<_>>(), "{y}");
    }
}

#[test]
fn lunar_months_match_the_official_dates() {
    for (y, list) in MONTHS { for (m, (a, b, c)) in (1..).zip(list) {
        assert_eq!(lunar::date(y, m, 1), Some(d(a, b, c)));
        assert_eq!(lunar::of(d(a, b, c)), Some(lunar::Lunar { year: y, month: m, day: 1, leap: false }));
    } }
    for (y, a, b, c) in FEASTS {
        assert_eq!([(1, 1), (4, 8), (8, 15)].map(|(m, k)| lunar::date(y, m, k)), [a, b, c].map(|(m, k)| Some(d(y, m, k))), "{y}");
    }
}

#[test]
fn lunar_days_run_without_gaps() {
    let (first, last) = (d(1912, 2, 18), d(2051, 2, 10));
    assert_eq!((lunar::of(first.add(-1)), lunar::of(last.add(1))), (None, None));
    let mut before = lunar::of(first).unwrap();
    assert_eq!((before.year, text(first), text(last)), (1912, "1.1".into(), "12.29".into()));
    for i in 1..=last.days_since(first) {
        let l = lunar::of(first.add(i)).unwrap();
        let next = l.day == before.day + 1 && (l.year, l.month, l.leap) == (before.year, before.month, before.leap);
        let turned = l.day == 1 && before.day >= 29 && ((l.month == before.month && l.leap && !before.leap) || (!l.leap && l.month == before.month % 12 + 1));
        assert!((next || turned) && l.day <= 30, "{before:?} {l:?}");
        if !l.leap { assert_eq!(lunar::date(l.year, l.month, l.day), Some(first.add(i))) }
        before = l;
    }
    assert_eq!((lunar::date(2026, 13, 1), lunar::date(2026, 1, 0), lunar::date(2026, 1, 31), lunar::date(1911, 1, 1)), (None, None, None, None));
}

#[test]
fn leap_months_and_days_close_to_midnight() {
    // 2025 has a second sixth month, 2033 a second eleventh month
    assert_eq!([text(d(2025, 7, 24)), text(d(2025, 7, 25)), text(d(2025, 8, 23)), text(d(2033, 12, 22)), text(d(2026, 12, 23))], ["6.30", "윤6.1", "7.1", "윤11.1", "11.15"]);
    // New moon at 23:58 and solar terms seconds before midnight
    assert_eq!([text(d(2017, 2, 25)), text(d(2017, 2, 26))], ["1.29", "2.1"]);
    assert_eq!([lunar::term(d(2030, 2, 18)), lunar::term(d(2030, 2, 19)), lunar::term(d(2021, 2, 3))], [Some("우수"), None, Some("입춘")]);
}

#[test]
fn every_year_has_all_solar_terms() {
    for y in 1962..=2050 { assert_eq!((0..366).filter(|i| { let t = d(y, 1, 1).add(*i); t.ymd().0 == y && lunar::term(t).is_some() }).count(), 24, "{y}") }
    assert_eq!((lunar::term(d(1961, 12, 22)), lunar::term(d(2051, 1, 5))), (None, None));
}
