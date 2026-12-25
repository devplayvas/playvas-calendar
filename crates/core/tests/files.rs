//! Files of other calendars, in the shape that Google Calendar, Outlook and Apple Calendar write them.
use playvas_calendar_core::{style::Style, date::Date, ics::{self, *}, more::{More, Sign}, note, repeat::Repeat, table};

fn d(m: u32, k: u32) -> Date { Date::new(2026, m, k).unwrap() }
fn seoul(utc: i64) -> i64 { utc + 540 }
fn file(body: &str) -> String { format!("BEGIN:VCALENDAR\nVERSION:2.0\n{body}\nEND:VCALENDAR\n").replace('\n', "\r\n") }
fn event(body: &str) -> String { format!("BEGIN:VEVENT\n{body}\nEND:VEVENT") }
fn read(body: &str) -> Read { ics::read(&file(body), &seoul).unwrap() }
/// One entry as it is written in a day, with its end.
fn show(e: &Found) -> String {
    let mut out = format!("{}/{} {}", e.date.month(), e.date.day(), note::format(&e.line, e.date));
    if let Some((h, m)) = e.more.until { out += &format!(" -{h:02}:{m:02}") }
    for (d, own) in &e.days { out += &format!(" | {}/{} {}", d.month(), d.day(), own.as_ref().map_or("-".into(), |o| format!("{}/{} {}", o.date.month(), o.date.day(), note::format(&o.line, o.date)))) }
    out
}
fn all(r: &Read) -> Vec<String> { r.entries.iter().map(show).collect() }
fn left(r: &Read) -> Vec<(&str, Why)> { r.left.iter().map(|l| (l.title.as_str(), l.why)).collect() }

const GOOGLE: &str = "PRODID:-//Google Inc//Google Calendar 70.9054//EN
CALSCALE:GREGORIAN
METHOD:PUBLISH
X-WR-CALNAME:me
X-WR-TIMEZONE:Asia/Seoul
BEGIN:VTIMEZONE
TZID:Asia/Seoul
X-LIC-LOCATION:Asia/Seoul
BEGIN:STANDARD
TZOFFSETFROM:+0900
TZOFFSETTO:+0900
TZNAME:GMT+9
DTSTART:19700101T000000
END:STANDARD
END:VTIMEZONE
BEGIN:VEVENT
DTSTART:20261224T080000Z
DTEND:20261224T083000Z
DTSTAMP:20261223T010203Z
UID:abc123@google.com
CREATED:20261201T000000Z
DESCRIPTION:예약 번호 0412<br>초 <b>큰 것</b> 6개\\, 작은 것 3개&nbsp;<a href=\"https://a.kr\">
 주소</a>
LOCATION:성수동\\, 제과점
SEQUENCE:0
STATUS:CONFIRMED
SUMMARY:케이크 찾기\\; 둘
TRANSP:OPAQUE
BEGIN:VALARM
ACTION:DISPLAY
DESCRIPTION:This is an event reminder
TRIGGER:-P0DT1H0M0S
END:VALARM
BEGIN:VALARM
ACTION:EMAIL
TRIGGER:-P0DT0H10M0S
END:VALARM
END:VEVENT
BEGIN:VEVENT
DTSTART;VALUE=DATE:20261228
DTEND;VALUE=DATE:20270101
UID:trip@google.com
SUMMARY:연말 휴가
END:VEVENT
BEGIN:VEVENT
DTSTART;TZID=Asia/Seoul:20261201T100000
DTEND;TZID=Asia/Seoul:20261201T110000
RRULE:FREQ=WEEKLY;WKST=SU;UNTIL=20270131T145959Z;BYDAY=TU
EXDATE;TZID=Asia/Seoul:20261208T100000
UID:team@google.com
SUMMARY:팀 회의
END:VEVENT
BEGIN:VEVENT
DTSTART;TZID=Asia/Seoul:20261216T140000
DTEND;TZID=Asia/Seoul:20261216T150000
UID:team@google.com
RECURRENCE-ID;TZID=Asia/Seoul:20261215T100000
SUMMARY:팀 회의 (오후)
END:VEVENT
BEGIN:VEVENT
DTSTART;VALUE=DATE:20261213
DTEND;VALUE=DATE:20261214
RRULE:FREQ=YEARLY
UID:mom@google.com
SUMMARY:어머니 생신
END:VEVENT
BEGIN:VEVENT
DTSTART:20261224T130000Z
DTEND:20261224T160000Z
UID:night@google.com
SUMMARY:심야 영화
END:VEVENT";

#[test]
fn a_file_of_google() {
    let r = read(GOOGLE);
    assert_eq!(all(&r), ["12/24 17:00 케이크 찾기; 둘 10분 전, 1시간 전 알림 -17:30", "12/28 12/28~12/31 연말 휴가", "12/1 매주 화 1/31까지 10:00 팀 회의 -11:00 | 12/8 - | 12/15 12/16 14:00 팀 회의 (오후)", "12/13 매년 12/13 어머니 생신", "12/24 22:00 심야 영화 -01:00"]);
    assert_eq!((r.entries[0].more.place.as_str(), r.entries[0].more.memo.as_str()), ("성수동, 제과점", "예약 번호 0412\n초 큰 것 6개, 작은 것 3개 주소"));
    assert!(r.left.is_empty() && r.altered.is_empty());
    assert_eq!(r.range(), Some((d(12, 1), d(12, 28))));
    // The same file gives the same entries
    assert_eq!(read(GOOGLE), r);
}

const OUTLOOK: &str = "PRODID:-//Microsoft Corporation//Outlook 16.0 MIMEDIR//EN
METHOD:PUBLISH
BEGIN:VTIMEZONE
TZID:Korea Standard Time
BEGIN:STANDARD
DTSTART:16010101T000000
TZOFFSETFROM:+0900
TZOFFSETTO:+0900
END:STANDARD
END:VTIMEZONE
BEGIN:VEVENT
CLASS:PUBLIC
DTEND;TZID=\"Korea Standard Time\":20261210T160000
DTSTART;TZID=\"Korea Standard Time\":20261210T150000
RRULE:FREQ=MONTHLY;COUNT=3;BYDAY=TH;BYSETPOS=2
SUMMARY;LANGUAGE=ko:월간 보고
UID:040000008200E00074C5B7101A82E008
X-MICROSOFT-CDO-BUSYSTATUS:BUSY
BEGIN:VALARM
TRIGGER:-PT15M
ACTION:DISPLAY
DESCRIPTION:Reminder
END:VALARM
END:VEVENT
BEGIN:VEVENT
DTSTART;VALUE=DATE:20261225
DTEND;VALUE=DATE:20261226
SUMMARY:가족 식사
UID:dinner
BEGIN:VALARM
TRIGGER:-PT15H
ACTION:DISPLAY
END:VALARM
END:VEVENT
BEGIN:VEVENT
DTSTART;TZID=\"Korea Standard Time\":20261201T090000
DTEND;TZID=\"Korea Standard Time\":20261201T093000
RRULE:FREQ=DAILY;INTERVAL=1;UNTIL=20261204T000000Z;BYDAY=MO,TU,WE,TH,FR
SUMMARY:아침 점검
UID:daily
END:VEVENT";

#[test]
fn a_file_of_outlook() {
    let r = read(OUTLOOK);
    assert_eq!(all(&r), ["12/10 매월 둘째 목 2/11까지 15:00 월간 보고 15분 전 알림 -16:00", "12/25 가족 식사 1일 전 알림", "12/1 매주 월화수목금 12/4까지 09:00 아침 점검 -09:30"]);
    assert!(r.left.is_empty());
}

const NEW_YORK: &str = "BEGIN:VTIMEZONE
TZID:America/New_York
BEGIN:DAYLIGHT
TZOFFSETFROM:-0500
TZOFFSETTO:-0400
DTSTART:20070311T020000
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU
END:DAYLIGHT
BEGIN:STANDARD
TZOFFSETFROM:-0400
TZOFFSETTO:-0500
DTSTART:20071104T020000
RRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU
END:STANDARD
END:VTIMEZONE\n";

#[test]
fn times_of_other_zones() {
    let one = |at: &str| event(&format!("DTSTART;TZID=America/New_York:{at}\nSUMMARY:통화\nUID:{at}"));
    let r = read(&format!("{NEW_YORK}{}\n{}\n{}\n{}", one("20260701T200000"), one("20261224T200000"), one("20260308T030000"), one("20260308T013000")));
    assert_eq!(all(&r), ["7/2 09:00 통화", "12/25 10:00 통화", "3/8 16:00 통화", "3/8 15:30 통화"]);
    // It would begin at another time in winter, or on another day of the week
    let again = |zone: &str, at: &str| event(&format!("DTSTART{zone}:{at}\nRRULE:FREQ=WEEKLY;BYDAY=TH\nSUMMARY:{at}"));
    let r = read(&format!("{NEW_YORK}{}\n{}\n{}\n{}", again(";TZID=America/New_York", "20261224T090000"), again("", "20261224T200000Z"), again("", "20261224T010000Z"), again(";TZID=Mars/Base", "20261224T010000")));
    assert_eq!(left(&r), [("20261224T090000", Why::Zone), ("20261224T200000Z", Why::Zone), ("20261224T010000", Why::Zone)]);
    assert_eq!(all(&r), ["12/24 매주 목 10:00 20261224T010000Z"]);
    // Whoever lives there sees the times as they are written
    let there = |utc: i64| { let summer = (d(3, 8).number() as i64 * 1440 + 420..d(11, 1).number() as i64 * 1440 + 360).contains(&utc); utc - if summer { 240 } else { 300 } };
    let r = ics::read(&file(&format!("{NEW_YORK}{}\n{}", one("20260701T200000"), one("20261224T200000"))), &there).unwrap();
    assert_eq!(all(&r), ["7/1 20:00 통화", "12/24 20:00 통화"]);
}

#[test]
fn rules_of_other_programs() {
    let rule = |start: &str, r: &str| { let r = read(&event(&format!("DTSTART;VALUE=DATE:{start}\nRRULE:{r}\nSUMMARY:가"))); (r.entries.first().map_or("-".into(), |e| note::format(&e.line, e.date)), r.altered.len()) };
    for (start, r, to, altered) in [
        ("20261224", "FREQ=DAILY;COUNT=10", "매일 1/2까지 가", 0), ("20261224", "FREQ=DAILY;INTERVAL=3", "3일마다 가", 0), ("20261224", "FREQ=WEEKLY", "매주 목 가", 0),
        ("20261224", "FREQ=WEEKLY;INTERVAL=2;BYDAY=TH;WKST=SU", "격주 목 가", 0), ("20261224", "FREQ=MONTHLY;BYMONTHDAY=24", "매월 24일 가", 0), ("20261224", "FREQ=MONTHLY;BYDAY=4TH", "매월 넷째 목 가", 0),
        ("20261231", "FREQ=MONTHLY;BYDAY=-1TH", "매월 마지막 목 가", 0), ("20261231", "FREQ=MONTHLY;BYMONTHDAY=-1", "매월 말일 가", 0), ("20261231", "FREQ=MONTHLY;BYMONTHDAY=31", "매월 말일 가", 1),
        ("20261230", "FREQ=MONTHLY", "매월 30일 가", 1), ("20261230", "FREQ=MONTHLY;BYMONTHDAY=28,29,30;BYSETPOS=-1", "매월 30일 가", 0), ("20261224", "FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=24", "매년 12/24 가", 0),
        ("20260510", "FREQ=YEARLY;BYMONTH=5;BYDAY=2SU", "12개월마다 둘째 일 가", 0), ("20280229", "FREQ=YEARLY", "매년 2/29 가", 1), ("20260228", "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1", "매년 2/29 가", 0),
        ("20261224", "FREQ=WEEKLY;UNTIL=20261231;BYDAY=TH", "매주 목 12/31까지 가", 0),
    ] { assert_eq!(rule(start, r), (to.to_string(), altered), "{r}"); }
    for r in ["FREQ=HOURLY", "FREQ=WEEKLY;BYDAY=FR", "FREQ=WEEKLY;INTERVAL=2;BYDAY=TH,SU;WKST=SU", "FREQ=MONTHLY;BYMONTHDAY=1,15,24", "FREQ=MONTHLY;BYDAY=TH", "FREQ=YEARLY;BYWEEKNO=52", "FREQ=YEARLY;BYDAY=TH", "FREQ=YEARLY;BYMONTH=6,12", "FREQ=MONTHLY;BYDAY=5TH", "FREQ=DAILY;INTERVAL=0", "FREQ=DAILY;COUNT=0", "FREQ=DAILY;UNTIL=20261201", "", "FREQ", "FREQ=DAILY;INTERVAL=100", "FREQ=MONTHLY;BYMONTHDAY=-2", "FREQ=DAILY;BYMONTH=12", "FREQ=MONTHLY;BYMONTHDAY=24;BYSETPOS=2", "FREQ=MONTHLY;BYMONTHDAY=-1;BYSETPOS=1"] {
        let all = read(&event(&format!("DTSTART;VALUE=DATE:20261224\nRRULE:{r}\nSUMMARY:가")));
        assert_eq!((all.entries.len(), left(&all)), (0, vec![("가", Why::Rule)]), "{r}");
    }
}

#[test]
fn broken_files_give_what_can_be_read() {
    assert!([ "", "hello", "제목,날짜\n가,2026-12-24", "BEGIN:VCARD\nEND:VCARD"].iter().all(|t| ics::read(t, &seoul).is_none()));
    let r = ics::read("BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:하나\nDTSTART:20261224T100000\nEND:VEVENT\nBEGIN:VEVENT\nSUMMARY:날짜 없음\nEND:VEVENT\nBEGIN:VEVENT\nSUMMARY:이상한 날\nDTSTART:20261399\nEND:VEVENT\nnonsense\n:\n;;;:\nBEGIN:VEVENT\nSUMMARY:긴 일\nDTSTART;VALUE=DATE:20260101\nDTEND;VALUE=DATE:20280101\nEND:VEVENT\nBEGIN:VEVENT\nSUMMARY:끊김\nDTSTART:20261225T1000", &seoul).unwrap();
    assert_eq!(all(&r), ["12/24 10:00 하나"]);
    assert_eq!(left(&r), [("날짜 없음", Why::Day), ("이상한 날", Why::Day), ("긴 일", Why::Long), ("끊김", Why::Broken)]);
    // Cut anywhere, also inside a character
    let whole = file(&format!("{GOOGLE}\n{NEW_YORK}{}", event("DTSTART;TZID=America/New_York:20260701T200000\nDURATION:P1DT2H\nSUMMARY:가")));
    for n in 0..whole.len() { let _ = ics::read(&String::from_utf8_lossy(&whole.as_bytes()[..n]), &seoul); let _ = ics::read(&String::from_utf8_lossy(&whole.as_bytes()[n..]), &seoul); }
}

#[test]
fn single_days_of_an_entry() {
    // An invitation to one day, a day that was cancelled, one entry that was cancelled
    let r = read("BEGIN:VEVENT\nUID:x\nRECURRENCE-ID:20261215T010000Z\nDTSTART:20261215T010000Z\nSUMMARY:초대\nEND:VEVENT
BEGIN:VEVENT\nUID:y\nRECURRENCE-ID;VALUE=DATE:20261208\nDTSTART;VALUE=DATE:20261208\nSTATUS:CANCELLED\nSUMMARY:요가\nEND:VEVENT\nBEGIN:VEVENT\nUID:y\nDTSTART;VALUE=DATE:20261201\nRRULE:FREQ=WEEKLY\nSUMMARY:요가\nEND:VEVENT
BEGIN:VEVENT\nUID:z\nDTSTART;VALUE=DATE:20261201\nSTATUS:CANCELLED\nSUMMARY:취소\nEND:VEVENT");
    assert_eq!(all(&r), ["12/1 매주 화 요가 | 12/8 -", "12/15 10:00 초대"]);
    assert!(r.left.is_empty());
}

/// Entries of every kind that this calendar has.
fn ours() -> (Vec<Found>, Vec<Loose>) {
    let one = |n: usize, date: Date, text: &str, more: More, days: Vec<(Date, Option<&str>)>| Found {
        id: ics::id(&["test", &n.to_string()]), date, line: note::parse(text, date).unwrap(), more, color: Some(n as u8 % 7),
        days: days.into_iter().map(|(d, t)| (d, t.map(|t| Own { date: d.add(1), line: note::parse(t, d.add(1)).unwrap(), more: More { memo: "하루만".into(), ..More::default() } }))).collect(), ours: true,
    };
    let none = More::default;
    let until = |h, m| More { until: Some((h, m)), ..More::default() };
    let all = vec![
        one(0, d(12, 24), "17:00 케이크; 찾기, 둘 \\n 셋 1시간 전, 정각 알림", More { until: Some((17, 30)), place: "성수동, 제과점".into(), link: "https://a.kr/?a=1,2;b".into(), memo: "예약: 0412\n둘째 줄 \\ 끝".repeat(12), sign: Some(Sign::Gift), style: Style::from_code("marker ink=b3221a back=ffe27a bold large") }, vec![]),
        one(1, d(12, 28), "D-day 12/28~12/31 연말 휴가 당일, 1주 전 알림", none(), vec![]),
        one(2, d(12, 28), "☑ 12/28~12/30 10:00 출장", none(), vec![]), one(3, d(12, 28), "12/28~12/30 10:00 출장", until(9, 0), vec![]), one(4, d(12, 28), "12/28~12/30 10:00 출장", until(10, 0), vec![]),
        one(5, d(12, 24), "22:00 영화", until(1, 0), vec![]), one(6, d(12, 24), "22:00 하루", until(22, 0), vec![]), one(7, d(12, 24), "☐ 장보기", none(), vec![]),
        one(8, d(12, 1), "☐ 매주 화목 10:00 회의", until(11, 0), vec![(d(12, 8), None), (d(12, 10), Some("☑ 14:00 회의 옮김"))]),
        one(9, d(12, 31), "매월 말일 정산", none(), vec![]), one(10, d(12, 30), "매월 30일 2027/12/31까지 정산", none(), vec![]), one(11, d(12, 29), "격월 29일 09:00 정산", none(), vec![]),
        one(12, d(2, 28), "매년 2/29 생일", none(), vec![]), one(13, d(12, 1), "평일마다 09:00 점검", none(), vec![(d(12, 3), None)]), one(14, d(12, 25), "매월 25일 다음 평일 월급", none(), vec![(d(12, 25), Some("월급 확인"))]),
        one(15, d(9, 25), "매년 음력 8/15 추석", none(), vec![]), one(16, d(12, 24), "3주마다 목 12:00 점심", none(), vec![]), one(17, d(12, 24), "매월 넷째 목 모임", none(), vec![]),
        one(20, d(12, 24), "12/24~12/25 15:00 캠핑", More { link: "사내 메신저 3번".into(), memo: "  태그 <b>굵게</b> 넣기 &lt;br> <p> 끝".into(), ..none() }, vec![]), one(21, d(12, 26), "12/26~12/27 22:00 야간", until(6, 0), vec![]),
        one(22, d(12, 24), "12/24~12/26 09:00 자정", More { link: "naver.com/map".into(), ..until(0, 0) }, vec![]), one(23, d(12, 24), "12/24~12/25 00:00 자정 둘", none(), vec![]), one(24, d(12, 24), "12/24~12/25 00:00 자정 셋", until(0, 0), vec![]),
        one(18, d(12, 23), "12/23~12/24 매주 수 캠프", none(), vec![(d(12, 30), Some("12/31~1/2 캠프"))]), one(19, d(12, 24), "매월 24일 2027/2/24까지 23:59 끝", none(), vec![]),
    ];
    (all, vec![Loose { id: ics::id(&["a"]), title: "겨울 이불, 꺼내기".into(), done: false, color: Some(1), style: Style::from_code("full back=2f6fe0 strike") }, Loose { id: ics::id(&["b"]), title: "끝낸 것".into(), done: true, color: None, style: Style::default() }])
}

#[test]
fn what_is_written_is_read_back() {
    let (all, loose) = ours();
    let text = ics::write(&all, &loose, "20261223T000000Z");
    assert!(text.split("\r\n").all(|l| l.len() <= 75) && !text.replace("\r\n", "").contains('\n'));
    let r = ics::read(&text, &seoul).unwrap();
    assert_eq!((r.left.len(), r.altered.len(), r.loose.clone()), (0, 0, loose.clone()));
    for (a, b) in all.iter().zip(&r.entries) { assert_eq!(a, b, "{}", show(a)) }
    assert_eq!(r.entries.len(), all.len());
    if let Ok(to) = std::env::var("ICS_OUT") { std::fs::write(to, &text).unwrap() }
}
/// The days other programs should show, for a comparison with another reader of such files.
#[test]
fn days_of_our_file() {
    let Ok(to) = std::env::var("ICS_DAYS") else { return };
    let mut out = String::new();
    for e in ours().0 {
        let show = |d: Date, t: &note::Line| format!("{:04}-{:02}-{:02} {} {}\n", d.ymd().0, d.month(), d.day(), t.time.map_or("-".into(), |t| format!("{:02}:{:02}", t.0, t.1)), t.title);
        let Some(r) = e.line.repeat.as_ref() else { out += &show(e.date, &e.line); continue };
        for (origin, day) in Repeat::days(r, e.date, e.date, Date::new(2028, 12, 31).unwrap()) {
            match e.days.iter().find(|d| d.0 == origin) { None => out += &show(day, &e.line), Some((_, None)) => {} Some((_, Some(o))) => out += &show(o.date, &o.line) }
        }
    }
    std::fs::write(to, out).unwrap();
}

#[test]
fn tables_of_other_programs() {
    let read = |t: &str| table::read(t).unwrap();
    // Google
    let r = read("Subject,Start Date,Start Time,End Date,End Time,All Day Event,Description,Location\n\"케이크, 둘\",12/24/2026,5:00 PM,12/24/2026,5:30 PM,False,\"예약 \"\"0412\"\"\n둘째 줄\",성수동\n휴가,12/28/2026,,12/31/2026,,True,,\n자정,12/24/2026,12:00 AM,12/24/2026,12:30 PM,,,\n");
    assert_eq!(all(&r), ["12/24 17:00 케이크, 둘 -17:30", "12/28 12/28~12/31 휴가", "12/24 00:00 자정 -12:30"]);
    assert_eq!(r.entries[0].more.memo, "예약 \"0412\"\n둘째 줄");
    // Outlook ends whole days at the beginning of the next one, spreadsheets in Korean have their own way
    let r = read("\"제목\",\"시작 날짜\",\"시작 시간\",\"종료 날짜\",\"종료 시간\",\"하루 종일\"\r\n\"회식\",\"2026-12-24\",\"오전 12:00:00\",\"2026-12-25\",\"오전 12:00:00\",\"True\"\r\n");
    assert_eq!(all(&r), ["12/24 회식"]);
    let r = read("날짜;시간;일정;비고\n2026. 12. 24.;오후 5시 반;치과;=1+1\n2026년 12월 25일;;성탄;\n20261226;9:00;산책;\n24;;이상함;\n2026-12-24;저녁쯤;모름;\n");
    assert_eq!(all(&r), ["12/24 17:30 치과", "12/25 성탄", "12/26 09:00 산책"]);
    assert_eq!(left(&r), [("이상함", Why::Day), ("모름", Why::Day)]);
    // The day comes first when no month could be meant
    assert_eq!(all(&read("title,date\na,24/12/2026\nb,01/02/2026\n")), ["12/24 a", "2/1 b"]);
    assert_eq!(all(&read("title,date\na,12/24/2026\nb,01/02/2026\n")), ["12/24 a", "1/2 b"]);
    assert!(["", "a,b\n1,2", "제목\n가"].iter().all(|t| table::read(t).is_none()));
    // The same line twice is two entries, and they are the same ones when the file is read again
    let t = "제목,날짜\n가,2026-12-24\n가,2026-12-24\n";
    assert!(read(t) == read(t) && read(t).entries[0].id != read(t).entries[1].id);
}

#[test]
fn a_table_is_read_back() {
    let (all, loose) = ours();
    // A table has no place to say that an end in the morning after, or at midnight, is meant as a second day
    let two = |e: &Found| e.line.span.is_some() && matches!(e.more.until, Some((0 | 6, 0)));
    let rows: Vec<_> = all.iter().filter(|e| e.line.repeat.is_none() && !two(e)).map(|e| (e.date, e.line.clone(), e.more.clone())).chain([(d(12, 1), note::parse("=HYPERLINK(1)", d(12, 1)).unwrap(), More { memo: "-3도, \"춥다\"".into(), ..More::default() })]).collect();
    let text = table::write(&rows, &loose);
    assert!(text.contains("\r\n'=HYPERLINK(1),"));
    let r = table::read(&text).unwrap();
    assert_eq!((r.left.len(), r.loose.iter().map(|l| (l.title.as_str(), l.done)).collect::<Vec<_>>()), (0, vec![("겨울 이불, 꺼내기", false), ("끝낸 것", true)]));
    for ((d, l, m), e) in rows.iter().zip(&r.entries) {
        assert_eq!((*d, &l.title, l.time, l.span, l.done, m.until, &m.memo, &m.place, &m.link), (e.date, &e.line.title, e.line.time, e.line.span, e.line.done, e.more.until, &e.more.memo, &e.more.place, &e.more.link));
    }
}

#[test]
fn ends_at_midnight() {
    let one = |from: &str, to: &str, more: &str| all(&read(&event(&format!("UID:a\nDTSTART:{from}\nDTEND:{to}\n{more}SUMMARY:행사"))));
    assert_eq!(one("20261224T090000", "20261226T000000", ""), ["12/24 12/24~12/25 09:00 행사"]);
    assert_eq!(one("20261224T200000", "20261225T000000", ""), ["12/24 20:00 행사 -00:00"]);
    assert_eq!(one("20261224T220000", "20261226T060000", ""), ["12/24 12/24~12/26 22:00 행사 -06:00"]);
    let whole = "X-MICROSOFT-CDO-ALLDAYEVENT:TRUE\n";
    assert_eq!(one("20261224T000000", "20261225T000000", whole), ["12/24 행사"]);
    assert_eq!(one("20261224T000000", "20261226T000000", whole), ["12/24 12/24~12/25 행사"]);
}

#[test]
fn a_zone_may_list_its_changes() {
    let zone = "BEGIN:VTIMEZONE\nTZID:America/New_York\nBEGIN:DAYLIGHT\nDTSTART:20250309T020000\nRDATE:20260308T020000,20270314T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\nEND:DAYLIGHT
BEGIN:STANDARD\nDTSTART:20251102T020000\nRDATE:20261101T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\nEND:STANDARD\nEND:VTIMEZONE\n";
    let at = |t: &str| all(&read(&format!("{zone}{}", event(&format!("UID:a\nDTSTART;TZID=America/New_York:{t}\nSUMMARY:통화")))));
    assert_eq!(at("20260701T200000"), ["7/2 09:00 통화"]);
    assert_eq!(at("20261224T200000"), ["12/25 10:00 통화"]);
}

#[test]
fn files_that_mean_harm() {
    let text = format!("BEGIN:VCALENDAR\n{}{}{}\nEND:VCALENDAR\n", "BEGIN:A\n".repeat(50_000), "END:B\n".repeat(50_000), event("UID:a\nDTSTART:20261224T090000\nSUMMARY:가"));
    assert!(ics::read(&text, &seoul).is_some());
    let r = read(&format!("{}\n{}", event("UID:a\nDTSTART:20261201T100000\nRRULE:FREQ=WEEKLY\nSUMMARY:회의"), event("UID:a\nRECURRENCE-ID;RANGE=THISANDFUTURE:20261215T100000\nDTSTART:20261215T140000\nSUMMARY:오후")));
    assert_eq!((all(&r), left(&r)), (vec!["12/1 매주 화 10:00 회의".to_string()], vec![("오후", Why::Rule)]));
}

#[test]
fn dates_of_tables() {
    let one = |t: &str| { let r = table::read(t).unwrap(); (all(&r), r.left.len()) };
    let two = |a: &str, b: &str| (vec![a.to_string(), b.to_string()], 0);
    assert_eq!(one("제목,날짜\n치과,26/12/24\n회의,26/12/05\n"), two("12/24 치과", "12/5 회의"));
    assert_eq!(one("subject,date\n치과,12/24/26\n회의,12/05/26\n"), two("12/24 치과", "12/5 회의"));
    // It could be 2024 as well
    assert_eq!(one("subject,date\n치과,26/12/24\n"), (vec![], 1));
    assert_eq!(one("제목,시작일,종료일\n치과,2026-12-24 15:00,2026-12-24 16:00:00\n회의,2026. 12. 25. 오후 3:30,\n"), two("12/24 15:00 치과 -16:00", "12/25 15:30 회의"));
    // Whole days as spreadsheets write them, and days of the week
    assert_eq!(one("제목,시작일,종료일\n여행,2026-12-24 00:00:00,2026-12-26 00:00:00\n회의,2026-12-25(금),\n"), two("12/24 12/24~12/26 여행", "12/25 회의"));
    assert_eq!(one("제목,시작일\n가,2026-12-24T15:00:00+09:00\n"), (vec![], 1), "not without a word");
    assert_eq!(one("\n제목;날짜\n가;2026-12-24\n나;2026-12-25\n"), two("12/24 가", "12/25 나"));
}
