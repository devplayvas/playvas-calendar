use playvas_calendar_core::note::*;

fn line(done: Option<bool>, time: Option<(u8, u8)>, title: &str) -> Option<Line> {
    Some(Line { done, time, title: title.into() })
}

#[test]
fn recognised_lines() {
    for (text, want) in [
        ("병원 예약 확인", line(None, None, "병원 예약 확인")),
        ("15:30 은행 상담", line(None, Some((15, 30)), "은행 상담")),
        ("9:05  헬스", line(None, Some((9, 5)), "헬스")),
        ("[] 우유, 계란", line(Some(false), None, "우유, 계란")),
        ("[x] 9:00 세탁소", line(Some(true), Some((9, 0)), "세탁소")),
        ("☑ 장보기", line(Some(true), None, "장보기")),
        ("오후 3시 회의", line(None, Some((15, 0)), "회의")),
        ("오후3시 반 회의", line(None, Some((15, 30)), "회의")),
        ("저녁 7시 20분 약속", line(None, Some((19, 20)), "약속")),
        ("오전 12시 출발", line(None, Some((0, 0)), "출발")),
        ("오후 12:10 점심", line(None, Some((12, 10)), "점심")),
        ("밤 12시 해돋이 출발", line(None, Some((0, 0)), "해돋이 출발")),
        ("밤 1시 출발", line(None, Some((1, 0)), "출발")),
        ("밤 2시 30분 비행기", line(None, Some((2, 30)), "비행기")),
        ("새벽 5시 등산", line(None, Some((5, 0)), "등산")),
        ("아침 7시 산책", line(None, Some((7, 0)), "산책")),
        ("밤 11시 영화", line(None, Some((23, 0)), "영화")),
    ] { assert_eq!(parse(text), want, "{text}") }
}

#[test]
fn text_that_only_looks_like_a_time() {
    for text in ["3시 회의", "오후 3시간 운동", "24:00 마감", "12:60 숫자", "1:5 비율", "10:30", "오후 13시 회의", "저녁 12시 약속", "아침 12시 약속", "저녁 3시 약속", "새벽 9시 약속", "밤 0시 출발", "2026 계획", "오전", "100:20 점수", "15:30분 회의"] {
        assert_eq!(parse(text), line(None, None, text));
    }
    for empty in ["", "  \t", "[ ]", "☐  "] { assert_eq!(parse(empty), None) }
}

#[test]
fn writing_a_line_and_reading_it_back() {
    for text in ["15:30 은행", "☐ 07:00 10:00 두 시각", "☑ 장보기", "[ ] [ ] 겹친 네모", "오후 1시 반 오후 2시", "☐ 10:30", "🇰🇷 15:30 경기", "a\tb\u{b}c"] {
        let once = parse(text).unwrap();
        assert_eq!(parse(&format(&once)), Some(once), "{text}");
    }
}

#[test]
fn check_box_on_and_off() {
    assert_eq!(toggle_box("장보기"), "☐ 장보기");
    assert_eq!(toggle_box("☑ 장보기"), "장보기");
    assert_eq!(toggle_box(""), "☐ ");
}
