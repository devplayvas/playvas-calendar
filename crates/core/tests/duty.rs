use playvas_calendar_core::{date::Date, duty::*, find::find};

fn d(k: i32) -> Date { Date::new(2026, 12, 1).unwrap().add(k - 1) }
fn order(s: &str) -> Vec<String> { read(s) }

#[test]
fn orders_are_read_in_many_forms() {
    let five = ["주간", "주간", "야간", "비번", "휴무"];
    for s in ["주간·주간·야간·비번·휴무", "주간 주간 야간 비번 휴무", "주간, 주간, 야간, 비번, 휴무", "주간-주간-야간-비번-휴무", " 주간/주간/야간/비번/휴무\n", "주간→주간→야간→비번→휴무"] { assert_eq!(order(s), five, "{s}"); }
    assert_eq!(order("주주야야비휴"), ["주", "주", "야", "야", "비", "휴"]);
    assert_eq!(order("D D E E N N OFF OFF"), ["D", "D", "E", "E", "N", "N", "OFF", "OFF"]);
    assert_eq!(order("DDEENNOO"), ["D", "D", "E", "E", "N", "N", "O", "O"]);
    assert_eq!(order("비번 휴무 1조"), ["비번", "휴무", "1조"]);
    assert!(order(" · , ").is_empty());
    assert_eq!(order("아주아주긴근무이름하나"), ["아주아주긴근무이"]);
    assert_eq!(order(&"주간 ".repeat(90)).len(), LONGEST);
    let many: Vec<String> = (0..20).map(|n| format!("근무{n}")).collect();
    assert_eq!(order(&many.join(" ")).len(), KINDS);
}

#[test]
fn an_order_starts_over_in_both_directions() {
    let mut t = Duties::default();
    t.set(order("주간 야간 휴무"), d(10), None);
    let names: Vec<_> = (7..=14).map(|k| t.on(d(k)).unwrap()).collect();
    assert_eq!(names, ["주간", "야간", "휴무", "주간", "야간", "휴무", "주간", "야간"]);
    t.align(d(10), 2);
    assert_eq!((t.on(d(9)), t.on(d(10)), t.on(d(11))), (Some("야간"), Some("휴무"), Some("주간")));
}

#[test]
fn a_new_order_can_leave_the_past_as_it_was() {
    let mut t = Duties::default();
    t.set(order("주간 휴무"), d(1), None);
    t.set(order("D E N"), d(10), Some(d(10)));
    assert_eq!((t.on(d(8)), t.on(d(9)), t.on(d(10)), t.on(d(12))), (Some("휴무"), Some("주간"), Some("D"), Some("N")));
    assert_eq!(t.names(), ["D", "E", "N", "주간", "휴무"]);
    // Without duties from a day on, and again
    t.set(Vec::new(), d(20), Some(d(20)));
    assert_eq!((t.on(d(19)), t.on(d(20)), t.on(d(400))), (Some("D"), None, None));
    // The same day again replaces it
    t.set(order("A B"), d(20), Some(d(20)));
    assert_eq!((t.rotas.len(), t.on(d(21))), (3, Some("B")));
    t.set(Vec::new(), d(20), None);
    assert_eq!(t, Duties::default());
}

#[test]
fn stored_orders_are_read_back() {
    let mut t = Duties::default();
    t.set(order("주간 야간 휴무"), d(1), None);
    t.set(order("D E"), d(9), Some(d(9)));
    t.paint("야간", 3);
    assert_eq!(Duties::from_code(&t.code(), &t.color_code()), t);
    assert_eq!((t.color("야간"), t.color("휴무"), t.color("주간")), (3, 0, 4));
    t.set(Vec::new(), d(20), Some(d(20)));
    assert_eq!(Duties::from_code(&t.code(), &t.color_code()), t);
    assert_eq!(Duties::from_code("", ""), Duties::default());
    assert_eq!(Duties::from_code("x/y/z;;1", "a=99,b,=3").rotas, []);
}

#[test]
fn letters_for_narrow_cells_differ() {
    let mut t = Duties::default();
    t.set(order("오전 오후 야간 휴무"), d(1), None);
    let all: Vec<_> = (1..=4).map(|k| t.shown(d(k)).unwrap().short).collect();
    assert_eq!(all, ["전", "후", "야", "휴"]);
}

#[test]
fn titles_are_found_by_words_and_first_consonants() {
    assert_eq!(find("헬스 등록 연장", "헬스"), Some(vec![0..2]));
    assert_eq!(find("헬스 등록 연장", "연장 헬"), Some(vec![6..8, 0..1]));
    assert_eq!(find("헬스 등록", "ㅎㅅ"), Some(vec![0..2]));
    assert_eq!(find("헬스 등록", "ㅅㅎ"), None);
    assert_eq!(find("Team Meeting", "meet"), Some(vec![5..9]));
    assert_eq!(find("🏥 병원", "병원"), Some(vec![2..4]));
    assert_eq!(find("병원", ""), Some(vec![]));
    assert_eq!(find("", "병"), None);
}
