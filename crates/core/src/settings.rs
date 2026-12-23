//! Content of the settings: what stands on each page, and what a click does.
use crate::{date::Date, duty::Duties, layout::*, panel::{self, Group, Panel, Row, Value}};

pub const PAGES: [&str; 6] = ["일반", "화면", "일정", "근무", "백업", "정보"];
pub const DUTY: usize = 3;
pub const TEXT_SIZES: [u32; 5] = [85, 100, 115, 130, 150];
pub const THEME_NAMES: [&str; 3] = ["유리", "한지", "잉크"];
pub const SIZE_NAMES: [&str; 4] = ["작게", "보통", "크게", "전체"];
/// Numbers of weeks that can be chosen. 0 = as many as the month has.
pub const WEEKS: [u32; 6] = [0, 1, 2, 3, 4, 6];
/// Opacity of the days in percent. 0 = that of the theme. Below 80 the red days are hard to read on some desktops.
pub const OPACITIES: [u32; 4] = [0, 100, 90, 80];
/// Minutes until a reminder comes again.
pub const AGAIN: [u32; 4] = [5, 10, 30, 60];

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Act {
    Page(usize), Close,
    Start(bool), Visible(bool), Locked(bool), WeekStart(u32),
    Size(usize), Text(u32), Weeks(u32), Lunar(bool), Terms(bool), Ddays(bool), SaturdayBlue(bool),
    Theme(usize), Opacity(u32),
    Color(u8),
    Duties(bool), /// Uses the order that was typed, for all days or from today on.
    Order { all: bool }, /// Today has this place in the order.
    Align(usize), DutyColor(String, u8),
    Remind(bool), Again(u32),
    BackUp, Folder,
    Restore(String), /// Asks before something that cannot be taken back.
    Ask(Option<Box<Act>>),
    Source,
}

/// A copy that can be restored.
#[derive(Clone, Debug)]
pub struct Backup { pub day: Date, /// Hour and minute, when it was made before a restore.
    pub before: Option<(u32, u32)>, pub file: String }

/// Everything the settings show.
#[derive(Clone, Debug)]
pub struct State {
    pub today: Date,
    pub start: bool, pub visible: bool, pub locked: bool, pub week_start: u32,
    pub text: u32, pub weeks: u32, pub lunar: bool, pub terms: bool, pub ddays: bool, pub saturday_blue: bool,
    pub theme: usize, pub opacity: u32,
    pub color: u8,
    pub duties: Duties, pub duties_on: bool,
    /// The order in the text control can be used: for all days, from today on.
    pub usable: (bool, bool),
    pub remind: bool, pub again: u32,
    /// More than one order is stored, and using one for all days removes the others.
    pub several: bool,
    /// The newest first, those made before a restore at the end.
    pub backups: Vec<Backup>,
    /// What waits for a confirmation.
    pub ask: Option<Act>,
    pub version: String,
}

fn row(name: &str, value: Value<Act>) -> Row<Act> { Row { name: name.into(), value } }
fn group(name: &str, rows: Vec<Row<Act>>) -> Group<Act> { Group { name: name.into(), rows } }
fn choice<T: PartialEq + Copy>(all: impl IntoIterator<Item = (String, T)>, now: T, does: impl Fn(T) -> Act) -> Value<Act> {
    Value::Choice(all.into_iter().map(|(n, v)| (n, v == now, does(v))).collect())
}
fn date(d: Date) -> String { let (y, m, k) = d.ymd(); format!("{y}-{m:02}-{k:02}") }

pub fn page(s: &State, page: usize, palette: [u32; 7]) -> Vec<Group<Act>> {
    let numbered = |names: &[&str]| names.iter().enumerate().map(|(i, n)| (n.to_string(), i)).collect::<Vec<_>>();
    let on = Value::Switch::<Act>;
    match page {
        0 => vec![
            group("실행", vec![row("시작 프로그램", on(s.start, Act::Start(!s.start))), row("달력 표시", on(s.visible, Act::Visible(!s.visible))), row("잠금", on(s.locked, Act::Locked(!s.locked)))]),
            group("달력", vec![row("한 주의 시작", choice([("일요일".to_string(), 0), ("월요일".to_string(), 1)], s.week_start, Act::WeekStart))]),
        ],
        1 => vec![
            group("테마", vec![
                row("테마", choice(numbered(&THEME_NAMES), s.theme, Act::Theme)),
                row("불투명도", choice(OPACITIES.map(|n| (if n == 0 { "기본".into() } else { format!("{n}%") }, n)), s.opacity, Act::Opacity)),
            ]),
            group("크기", vec![
                row("크기", Value::Buttons(numbered(&SIZE_NAMES).into_iter().map(|(n, i)| (n, Some(Act::Size(i)))).collect())),
                row("글자 크기", choice(TEXT_SIZES.map(|t| (format!("{t}%"), t)), s.text, Act::Text)),
                row("표시 주", choice(WEEKS.map(|n| (if n == 0 { "자동".into() } else { format!("{n}주") }, n)), s.weeks, Act::Weeks)),
            ]),
            group("표시", vec![
                row("음력", on(s.lunar, Act::Lunar(!s.lunar))), row("24절기", on(s.terms, Act::Terms(!s.terms))), row("D-day", on(s.ddays, Act::Ddays(!s.ddays))),
                row("토요일 색", choice([("빨강".to_string(), false), ("파랑".to_string(), true)], s.saturday_blue, Act::SaturdayBlue)),
            ]),
        ],
        2 => vec![
            group("일정", vec![row("기본 색", Value::Colors(s.color, palette, |c, _| Act::Color(c), Act::Close))]),
            group("알림", vec![
                row("알림", on(s.remind, Act::Remind(!s.remind))),
                row("다시 알림", choice(AGAIN.map(|n| (if n == 60 { "1시간".into() } else { format!("{n}분") }, n)), s.again, Act::Again)),
            ]),
        ],
        DUTY => {
            let usable = |ok: bool, all| ok.then_some(if all && s.several { Act::Ask(Some(Act::Order { all }.into())) } else { Act::Order { all } });
            let asked = s.usable.0 && s.ask == Some(Act::Order { all: true });
            let mut all = vec![group("근무표", vec![
                row("근무 표시", on(s.duties_on, Act::Duties(!s.duties_on))),
                row("근무 순서", Value::Field),
                row("적용", if asked { Value::Confirm { no: ("취소".into(), Act::Ask(None)), yes: ("전체".into(), Act::Order { all: true }) } } else { Value::Buttons(vec![("전체".into(), usable(s.usable.0, true)), ("오늘부터".into(), usable(s.usable.1, false))]) }),
            ])];
            if let Some(r) = s.duties.rota(s.today).filter(|r| !r.order.is_empty()) {
                let now = r.place(s.today);
                all.push(group("오늘 근무", vec![row("", Value::Days(r.order.iter().enumerate().map(|(i, n)| (n.clone(), Some(i) == now, Act::Align(i))).collect()))]));
            }
            let names = s.duties.names();
            if !names.is_empty() {
                let paint = |c: u8, a: &Act| if let Act::DutyColor(n, _) = a { Act::DutyColor(n.clone(), c) } else { a.clone() };
                all.push(group("색", names.iter().map(|n| row(n, Value::Colors(s.duties.color(n), palette, paint, Act::DutyColor(n.clone(), 0)))).collect()));
            }
            all
        }
        4 => {
            let last = s.backups.iter().find(|c| c.before.is_none());
            let mut all = vec![group("백업", vec![
                row("자동 백업", Value::Text("매일".into())),
                row("최근 백업", Value::Text(last.map_or("없음".into(), |c| date(c.day)))),
                row("백업", Value::Buttons(vec![("지금 백업".into(), Some(Act::BackUp)), ("폴더 열기".into(), Some(Act::Folder))])),
            ])];
            if !s.backups.is_empty() {
                all.push(group("복원", s.backups.iter().map(|c| (c, Act::Restore(c.file.clone()))).map(|(c, act)| row(&c.before.map_or(date(c.day), |(h, m)| format!("복원 전 {} {h:02}:{m:02}", date(c.day))), if s.ask.as_ref() == Some(&act) {
                    Value::Confirm { no: ("취소".into(), Act::Ask(None)), yes: ("복원".into(), act) }
                } else { Value::Buttons(vec![("복원".into(), Some(Act::Ask(Some(act.into()))))]) })).collect()));
            }
            all
        }
        _ => vec![group("Playvas Calendar", vec![
            row("버전", Value::Text(s.version.clone())), row("라이선스", Value::Text("GPL-3.0".into())), row("글꼴", Value::Text("Pretendard (OFL 1.1)".into())),
            row("소스 코드", Value::Buttons(vec![("GitHub".into(), Some(Act::Source))])),
        ])],
    }
}

pub fn compose(scale: f32, m: &dyn Measure, s: &State, chosen: usize, palette: [u32; 7], at: f32) -> Panel<Act> {
    panel::settings(scale, m, &PAGES, chosen, Act::Page, Act::Close, &page(s, chosen, palette), at)
}
