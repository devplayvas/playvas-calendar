use playvas_calendar_core::{date::*, holiday::*};

#[test]
fn dates_and_weekdays() {
    assert_eq!(Date::new(1970, 1, 1).unwrap().weekday(), 4);
    assert_eq!(Date::new(2026, 12, 22).unwrap().weekday(), 2);
    assert_eq!(Date::new(2024, 2, 29).unwrap().add(1).ymd(), (2024, 3, 1));
    assert!(Date::new(2026, 2, 29).is_none() && Date::new(1900, 2, 29).is_none() && Date::new(2000, 2, 29).is_some());
    let mut d = Date::new(1900, 1, 1).unwrap();
    let (mut y, mut m, mut k, mut w) = (1900, 1, 1, d.weekday());
    while y < 2101 {
        assert_eq!((d.ymd(), d.weekday(), Date::new(y, m, k)), ((y, m, k), w, Some(d)));
        (d, w, k) = (d.add(1), (w + 1) % 7, k + 1);
        if k > days_in_month(y, m) { (k, m) = (1, m + 1); if m > 12 { (m, y) = (1, y + 1) } }
    }
}

#[test]
fn weeks_of_a_month() {
    assert_eq!([weeks_in_month(2026, 2, 0), weeks_in_month(2026, 12, 0), weeks_in_month(2026, 5, 0), weeks_in_month(2026, 2, 1)], [4, 5, 6, 5]);
}

fn list(year: i32) -> Vec<(u32, u32, &'static str)> {
    holidays(year).iter().map(|h| (h.date.month(), h.date.day(), h.name)).collect()
}

#[test]
fn holidays_2026() {
    assert_eq!(list(2026), [
        (1, 1, "신정"), (2, 16, "설날 연휴"), (2, 17, "설날"), (2, 18, "설날 연휴"), (3, 1, "삼일절"), (3, 2, SUBSTITUTE), (5, 1, "노동절"), (5, 5, "어린이날"),
        (5, 24, "부처님오신날"), (5, 25, SUBSTITUTE), (6, 3, "지방선거"), (6, 6, "현충일"), (7, 17, "제헌절"), (8, 15, "광복절"), (8, 17, SUBSTITUTE),
        (9, 24, "추석 연휴"), (9, 25, "추석"), (9, 26, "추석 연휴"), (10, 3, "개천절"), (10, 5, SUBSTITUTE), (10, 9, "한글날"), (12, 25, "성탄절"),
    ]);
}

#[test]
fn holidays_2027() {
    assert_eq!(list(2027), [
        (1, 1, "신정"), (2, 6, "설날 연휴"), (2, 7, "설날"), (2, 8, "설날 연휴"), (2, 9, SUBSTITUTE), (3, 1, "삼일절"), (5, 1, "노동절"), (5, 3, SUBSTITUTE), (5, 5, "어린이날"),
        (5, 13, "부처님오신날"), (6, 6, "현충일"), (7, 17, "제헌절"), (7, 19, SUBSTITUTE), (8, 15, "광복절"), (8, 16, SUBSTITUTE), (9, 14, "추석 연휴"), (9, 15, "추석"), (9, 16, "추석 연휴"),
        (10, 3, "개천절"), (10, 4, SUBSTITUTE), (10, 9, "한글날"), (10, 11, SUBSTITUTE), (12, 25, "성탄절"), (12, 27, SUBSTITUTE),
    ]);
}

#[test]
fn holidays_2025() {
    assert_eq!(list(2025), [
        (1, 1, "신정"), (1, 27, "임시공휴일"), (1, 28, "설날 연휴"), (1, 29, "설날"), (1, 30, "설날 연휴"), (3, 1, "삼일절"), (3, 3, SUBSTITUTE), (5, 5, "어린이날"), (5, 5, "부처님오신날"),
        (5, 6, SUBSTITUTE), (6, 3, "대통령선거"), (6, 6, "현충일"), (8, 15, "광복절"), (10, 3, "개천절"), (10, 5, "추석 연휴"), (10, 6, "추석"), (10, 7, "추석 연휴"), (10, 8, SUBSTITUTE), (10, 9, "한글날"), (12, 25, "성탄절"),
    ]);
    assert_eq!(name_of(Date::new(2025, 5, 5).unwrap()).as_deref(), Some("어린이날·부처님오신날"));
}

#[test]
fn one_substitute_when_chuseok_meets_foundation_day_2028() {
    let oct: Vec<_> = list(2028).into_iter().filter(|h| h.0 == 10).collect();
    assert_eq!(oct, [(10, 2, "추석 연휴"), (10, 3, "추석"), (10, 3, "개천절"), (10, 4, "추석 연휴"), (10, 5, SUBSTITUTE), (10, 9, "한글날")]);
}

#[test]
fn holidays_2028() {
    assert_eq!(list(2028), [
        (1, 1, "신정"), (1, 26, "설날 연휴"), (1, 27, "설날"), (1, 28, "설날 연휴"), (3, 1, "삼일절"), (4, 12, "국회의원선거"), (5, 1, "노동절"), (5, 2, "부처님오신날"), (5, 5, "어린이날"), (6, 6, "현충일"),
        (7, 17, "제헌절"), (8, 15, "광복절"), (10, 2, "추석 연휴"), (10, 3, "추석"), (10, 3, "개천절"), (10, 4, "추석 연휴"), (10, 5, SUBSTITUTE), (10, 9, "한글날"), (12, 25, "성탄절"),
    ]);
}

#[test]
fn no_substitutes_outside_the_table() {
    for y in [2014, 2020, 2021, 2024, 2041] {
        assert!(!known(y) && list(y).iter().all(|h| h.2 != SUBSTITUTE), "{y}");
    }
    assert!((2025..=2040).all(known));
}
