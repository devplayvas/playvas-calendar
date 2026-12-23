use playvas_calendar_core::{date::Date, holiday, lunar, repeat::*};

fn d(y: i32, m: u32, k: u32) -> Date { Date::new(y, m, k).unwrap() }
fn shown(r: &Repeat, start: Date, from: Date, to: Date) -> Vec<(i32, u32, u32)> { r.days(start, from, to).iter().map(|d| d.1.ymd()).collect() }

#[test]
fn weeks_and_days() {
    let start = d(2026, 12, 2);
    assert_eq!(shown(&Repeat::new(On::Week(1 << 3)), start, d(2026, 11, 1), d(2026, 12, 31)), [(2026, 12, 2), (2026, 12, 9), (2026, 12, 16), (2026, 12, 23), (2026, 12, 30)]);
    // Every second week counts weeks from Sunday, not seven days
    let two = Repeat { every: 2, ..Repeat::new(On::Week(1 << 1 | 1 << 3)) };
    assert_eq!(shown(&two, start, start, d(2026, 12, 31)), [(2026, 12, 2), (2026, 12, 14), (2026, 12, 16), (2026, 12, 28), (2026, 12, 30)]);
    let three = Repeat { every: 3, until: Some(d(2026, 12, 11)), ..Repeat::new(On::Day) };
    assert_eq!(shown(&three, start, d(2026, 12, 4), d(2027, 1, 31)), [(2026, 12, 5), (2026, 12, 8), (2026, 12, 11)]);
}

#[test]
fn months_and_years() {
    let month = |on, from, to| shown(&Repeat::new(on), d(2027, 1, 1), from, to);
    assert_eq!(month(On::Month(31), d(2027, 1, 1), d(2027, 4, 30)), [(2027, 1, 31), (2027, 2, 28), (2027, 3, 31), (2027, 4, 30)]);
    assert_eq!(month(On::Month(30), d(2028, 2, 1), d(2028, 3, 31)), [(2028, 2, 29), (2028, 3, 30)]);
    assert_eq!(month(On::Weekday(3, 3), d(2027, 1, 1), d(2027, 3, 31)), [(2027, 1, 20), (2027, 2, 17), (2027, 3, 17)]);
    assert_eq!(month(On::Weekday(5, 5), d(2027, 1, 1), d(2027, 3, 31)), [(2027, 1, 29), (2027, 2, 26), (2027, 3, 26)]);
    assert_eq!(month(On::Year(2, 29), d(2027, 1, 1), d(2029, 1, 1)), [(2027, 2, 28), (2028, 2, 29)]);
    let two = Repeat { every: 2, ..Repeat::new(On::Month(10)) };
    assert_eq!(shown(&two, d(2026, 12, 10), d(2026, 12, 1), d(2027, 5, 1)), [(2026, 12, 10), (2027, 2, 10), (2027, 4, 10)]);
}

#[test]
fn lunar_years() {
    let chuseok = Repeat::new(On::Lunar(8, 15));
    let days = shown(&chuseok, d(2025, 1, 1), d(2025, 1, 1), d(2040, 12, 31));
    let known: Vec<_> = (2025..=2040).flat_map(holiday::holidays).filter(|h| h.name == "추석").map(|h| h.date.ymd()).collect();
    assert_eq!(days, known);
    // One day a year: not in the leap month, and the 29th where there is no 30th
    for on in [(6, 15), (6, 30), (12, 30), (5, 30), (1, 1)] {
        let days = Repeat::new(On::Lunar(on.0, on.1)).days(d(2025, 1, 29), d(2025, 1, 29), d(2050, 1, 1));
        let years: Vec<_> = days.iter().map(|x| lunar::of(x.0).unwrap()).collect();
        assert!(years.windows(2).all(|w| w[1].year == w[0].year + 1) && years.len() >= 24, "{on:?}");
        assert!(years.iter().all(|l| !l.leap && l.month == on.0 && l.day <= on.1 && l.day + 1 >= on.1));
    }
}

#[test]
fn holidays_are_left_out_or_moved() {
    let skip = |r: Repeat| Repeat { holidays: Holidays::Skip, ..r };
    let next = |r: Repeat| Repeat { holidays: Holidays::Next, ..r };
    // December 25, 2026 is a Friday and a holiday
    assert_eq!(shown(&Repeat::workdays(), d(2026, 12, 21), d(2026, 12, 21), d(2026, 12, 31)).iter().map(|x| x.2).collect::<Vec<_>>(), [21, 22, 23, 24, 28, 29, 30, 31]);
    assert_eq!(shown(&skip(Repeat::new(On::Month(25))), d(2026, 11, 25), d(2026, 11, 1), d(2027, 1, 31)), [(2026, 11, 25), (2027, 1, 25)]);
    let pay = next(Repeat::new(On::Month(25)));
    assert_eq!(pay.days(d(2026, 11, 25), d(2026, 12, 1), d(2027, 1, 31)), [(d(2026, 12, 25), d(2026, 12, 28)), (d(2027, 1, 25), d(2027, 1, 25))]);
    // A long row of holidays, asked for in the middle of it
    assert_eq!(next(Repeat::new(On::Month(3))).days(d(2025, 1, 3), d(2025, 10, 9), d(2025, 10, 31)), [(d(2025, 10, 3), d(2025, 10, 10))]);
    // Moved days that meet are one
    assert_eq!(shown(&next(Repeat::new(On::Day)), d(2026, 12, 24), d(2026, 12, 24), d(2026, 12, 30)).iter().map(|x| x.2).collect::<Vec<_>>(), [24, 28, 29, 30]);
    // The same days whichever window they are asked for in
    for r in [pay, next(Repeat::new(On::Day)), next(Repeat::new(On::Week(0b1000011)))] {
        let all = r.days(d(2025, 1, 1), d(2025, 1, 1), d(2027, 12, 31));
        for from in 0..600 { let (a, b) = (d(2025, 1, 1).add(from), d(2025, 1, 1).add(from + 40)); assert_eq!(r.days(d(2025, 1, 1), a, b), all.iter().filter(|x| x.1 >= a && x.1 <= b).copied().collect::<Vec<_>>()) }
    }
}

#[test]
fn rules_that_never_show_are_noticed() {
    let start = d(2026, 12, 25);
    let skip = |on| Repeat { holidays: Holidays::Skip, ..Repeat::new(on) };
    assert!(!skip(On::Year(12, 25)).shows(start) && skip(On::Year(12, 24)).shows(d(2026, 12, 24)) && skip(On::Month(25)).shows(start) && skip(On::Day).shows(start));
    assert!(!Repeat { until: Some(start.add(-1)), ..Repeat::new(On::Day) }.shows(start) && Repeat { until: Some(start), ..Repeat::new(On::Day) }.shows(start));
}

#[test]
fn a_changed_rule_starts_in_the_same_week_or_month() {
    let wednesday = d(2026, 12, 23);
    let week = |days| Repeat::new(On::Week(days));
    assert_eq!(week(1 << 2).restart(wednesday, Some(d(2026, 12, 16))), Some(d(2026, 12, 22)));
    assert_eq!(week(1 << 4).restart(wednesday, Some(d(2026, 12, 16))), Some(d(2026, 12, 24)));
    assert_eq!(week(1 << 1).restart(wednesday, Some(d(2026, 12, 21))), Some(d(2026, 12, 28)), "not on or before the day before it");
    assert_eq!(week(1 << 1 | 1 << 3).restart(wednesday, None), Some(wednesday));
    assert_eq!(Repeat::new(On::Month(20)).restart(wednesday, None), Some(d(2026, 12, 20)));
    assert_eq!(Repeat::new(On::Year(3, 1)).restart(wednesday, Some(d(2026, 3, 5))), Some(d(2027, 3, 1)));
    assert_eq!(Repeat::new(On::Month(5)).first(wednesday), Some(d(2027, 1, 5)));
}

#[test]
fn unknown_codes_are_refused() {
    for code in ["", "FREQ=HOURLY", "FREQ=WEEKLY", "FREQ=WEEKLY;BYDAY=XX", "FREQ=DAILY;COUNT=3", "FREQ=DAILY;INTERVAL=0", "FREQ=MONTHLY;BYDAY=6MO", "FREQ=MONTHLY;BYDAY=O", "FREQ=YEARLY;BYMONTH=13;BYMONTHDAY=1", "FREQ=DAILY;UNTIL=20270230", "FREQ=DAILY;CALENDAR=LUNAR", "FREQ=MONTHLY;BYDAY=월"] { assert_eq!(Repeat::from_code(code), None, "{code}") }
}

#[test]
fn a_weekend_stays_together() {
    let saturday = Date::new(2026, 12, 5).unwrap();
    let r = Repeat { every: 2, ..Repeat::new(On::Week(WEEKEND)) };
    assert_eq!(r.days(saturday, saturday, saturday.add(30)).iter().map(|d| d.1.day()).collect::<Vec<_>>(), [5, 6, 19, 20, 2, 3]);
}

#[test]
fn a_rule_goes_along_to_another_day() {
    let (from, to) = (d(2026, 12, 23), d(2026, 12, 25)); // a Wednesday and a Friday
    let along = |on| Repeat::new(on).along(from, to).on;
    assert_eq!(along(On::Week(1 << 3)), On::Week(1 << 5));
    assert_eq!(along(On::Month(23)), On::Month(25));
    assert_eq!(along(On::Weekday(4, 3)), On::Weekday(4, 5));
    assert_eq!(along(On::Year(12, 23)), On::Year(12, 25));
    assert_eq!(along(On::Lunar(11, 15)), On::Lunar(11, 17));
    // Not made for the day
    for on in [On::Day, On::Week(WORKDAYS), On::Week(1 << 1), On::Month(5)] { assert_eq!(along(on), on) }
    // The rest stays as it is
    let r = Repeat { every: 2, until: Some(d(2027, 3, 1)), holidays: Holidays::Next, on: On::Week(1 << 3) };
    assert_eq!(r.along(from, to), Repeat { on: On::Week(1 << 5), ..r });
    // The last Thursday of a month becomes the third one, and there is no leap month
    assert_eq!(Repeat::new(On::Weekday(5, 4)).along(d(2026, 12, 31), d(2026, 12, 17)).on, On::Weekday(3, 4));
    for n in 0..3000 {
        let (a, b) = (from.add(n), from.add(n * 7 % 3000));
        for r in Repeat::choices(a) { let t = r.along(a, b); assert!(t.matches(b) || t.on == r.on, "{r} from {a:?} to {b:?}"); }
    }
}
