//! Content of the settings: what stands on each page, and what a click does.
use crate::{date::Date, duty::Duties, ics::{Left, Why}, hotkey::{HOTKEYS, Key}, layout::*, panel::{self, Group, Panel, Row, Value}, theme::{self, PALETTE, SHOWN, THEMES}, tone::{ACCENTS, swatch}, typeface::{self, Chosen, Installed, KINDS, PARTS, Stored}};
use std::rc::Rc;

pub const PAGES: [(&str, Icon); 12] = [("일반", Icon::Settings), ("테마", Icon::Palette), ("화면", Icon::Screen), ("글꼴", Icon::Letters), ("날짜", Icon::Date), ("일정", Icon::Entries), ("근무", Icon::Duties), ("조작", Icon::Controls), ("동기화", Icon::Sync), ("자료", Icon::Data), ("휴지통", Icon::Trash), ("정보", Icon::About)];
pub const START: usize = 0;
pub const LOOKS: usize = 1;
pub const SCREEN: usize = 2;
pub const LETTERS: usize = 3;
pub const DAYS: usize = 4;
pub const ENTRIES: usize = 5;
pub const DUTY: usize = 6;
pub const CONTROLS: usize = 7;
pub const SYNC: usize = 8;
pub const FILES: usize = 9;
pub const TRASH: usize = 10;
/// Lowest and highest size of the text in percent, and the step.
pub const TEXT: panel::Range3 = (80, 160, 5);
/// The same for each of `PARTS`, on top of it.
pub const PART: panel::Range3 = (70, 180, 5);
pub const SIZE_NAMES: [&str; 4] = ["작게", "보통", "크게", "전체"];
/// Numbers of weeks that can be chosen. 0 = as many as the month has.
pub const WEEKS: [u32; 6] = [0, 1, 2, 3, 4, 6];
/// Minutes until a reminder comes again.
pub const AGAIN: [u32; 4] = [5, 10, 30, 60];

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Act {
    Page(usize), Close,
    Start(bool), Visible(bool), Locked(bool), WeekStart(u32),
    Size(usize), Text(u32), MonthText(u32), DayText(u32), BodyText(u32), /// What the typeface is for: 0 = everything, then `PARTS`.
    Part(usize), /// Position in `KINDS`
    Kind(usize), Face(Chosen), Weeks(u32), DimPast(bool), Lunar(u32), Terms(bool), WeekNumbers(bool), Ddays(bool), SaturdayBlue(bool),
    Theme(usize), /// One that the user made.
    Own(String), /// Position in `theme::KINDS`
    Themes(usize), /// Opens the window in which one is made: empty, with a picture, or with the one that is used.
    NewTheme, PhotoTheme, EditTheme, /// From a file
    TakeTheme, DropTheme(String), /// Another one every day.
    Daily(bool), /// Colours that suit the desktop
    Follow(bool), /// In percent, 0 = as the theme needs it
    Opacity(u32), /// Position in `ACCENTS`
    Accent(Option<usize>),
    Color(u8),
    Duties(bool), /// Uses the order that was typed, for all days or from today on.
    Order { all: bool }, /// Today has this place in the order.
    Align(usize), DutyColor(String, u8),
    Remind(bool), Again(u32), /// The column next to the days
    Todos(bool), /// What was not done is also shown today.
    Overdue(bool),
    /// The wheel turns by weeks, not by months.
    ByWeeks(bool), /// Pictures of the screen show nothing of the calendar.
    Shield(bool), /// One click on an empty place of a day is enough for a new entry.
    OneClick(bool), Peek(bool),
    TrayDate(bool), /// A click on the icon opens the small calendar.
    TrayOpens(bool),
    Key(usize, Option<Key>), /// The next keys that are pressed are for this one.
    Listen(Option<usize>),
    /// Brings computers together through this, or no longer.
    Sync(Service), /// Asks which folder.
    SyncFolder, /// Opens the browser. Gives up on it. Forgets the account on this computer.
    SignIn, SignStop, SignOut, SyncNow, SyncAuto(bool), /// Also without a power supply.
    SyncBattery(bool),
    BackUp, Folder,
    /// Asks for a file, and takes what was read from it.
    Import, TakeIn, /// Leaves it.
    Leave,
    /// The days to write: all, this year, this month.
    Span(usize), Export { csv: bool },
    BringBack(String), EmptyTrash,
    Restore(String), /// Asks before something that cannot be taken back.
    Ask(Option<Box<Act>>),
    Source,
}

pub const SPANS: [&str; 3] = ["전체", "올해", "이번 달"];
/// Lines of what cannot be taken from a file.
const LISTED: usize = 30;
fn why(w: Why) -> &'static str {
    match w {
        Why::Rule => "지원하지 않는 반복", Why::Day => "날짜 확인 불가", Why::Zone => "시간대 확인 불가", Why::Long => "1년 초과", Why::Broken => "파일 손상",
        Why::LastDay => "없는 날은 말일", Why::Memo => "메모 뒷부분 제외",
    }
}

/// A copy that can be restored.
#[derive(Clone, Debug)]
pub struct Backup { pub day: Date, /// Hour and minute, when it was made before a restore.
    pub before: Option<(u32, u32)>, pub file: String }

/// What was read from a file.
#[derive(Clone, Debug, Default)]
pub struct Taken { pub name: String, pub new: usize, /// They were taken before.
    pub known: usize, pub days: Option<(Date, Date)>,
    /// What cannot be taken, and what will be a little different.
    pub left: Vec<Left>, pub altered: Vec<Left>,
    /// It was taken.
    pub done: bool }
/// Something that was removed.
#[derive(Clone, Debug)]
pub struct Gone { pub id: String, pub title: String, pub date: Option<Date>, pub repeats: bool, /// Days until it is gone for good.
    pub left: i64 }

/// What brings computers together.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Service { #[default] Off, Folder, Google }

/// How computers are brought together.
#[derive(Clone, Debug, Default)]
pub struct Together { pub service: Service, pub folder: String, /// This program can be used with Google Drive.
    pub google: bool, /// Address of who has signed in.
    pub account: String, /// The browser is open for it.
    pub signing: bool, /// They have to do it again.
    pub again: bool,
    pub auto: bool, pub battery: bool, /// When it was done last.
    pub last: String, pub busy: bool, /// Why it cannot be done.
    pub trouble: Option<&'static str>,
    /// Their names, and when they last wrote something.
    pub devices: Vec<(String, String)> }

/// Sizes and typefaces.
#[derive(Clone, Debug)]
pub struct Letters {
    /// Of each of `PARTS`, in percent.
    pub sizes: [u32; 3], pub chosen: [Chosen; 3],
    pub part: usize, pub kind: usize, pub search: String,
    pub installed: Rc<Vec<Installed>>, /// For each of `TYPEFACES`
    pub stored: Vec<Stored>,
}
impl Default for Letters { fn default() -> Self { Letters { sizes: [100; 3], chosen: Default::default(), part: 0, kind: 0, search: String::new(), installed: Default::default(), stored: Vec::new() } } }

/// The themes that the user made, with their names.
#[derive(Clone, Debug, Default)]
pub struct Themes { pub kind: usize, pub own: Vec<(String, String)>, /// Position of the one that is used.
    pub worn: Option<usize>, pub daily: bool }

/// Everything the settings show.
#[derive(Clone, Debug)]
pub struct State {
    pub today: Date,
    pub start: bool, pub visible: bool, pub locked: bool, pub week_start: u32,
    pub text: u32, pub letters: Letters, pub weeks: u32, pub dim_past: bool, /// 0 = off, 1 = the main days, 2 = all
    pub lunar: u32, pub terms: bool, pub week_numbers: bool, pub ddays: bool, pub saturday_blue: bool,
    pub theme: usize, pub themes: Themes, pub follow: bool, pub accent: Option<usize>,
    /// As it was chosen (0 = not), as it is, and the lowest that can be chosen.
    pub opacity: u32, pub dense: u32, pub least: u32,
    /// The calendar is dark. These windows follow it.
    pub dark: bool,
    /// Colour of the desktop, behind the pictures of the themes.
    pub desktop: u32,
    pub color: u8,
    pub duties: Duties, pub duties_on: bool,
    /// The order in the text control can be used: for all days, from today on.
    pub usable: (bool, bool),
    pub remind: bool, pub again: u32, pub todos: bool, pub overdue: bool,
    pub shield: bool, pub by_weeks: bool, pub one_click: bool, pub peek: bool, pub tray_date: bool, pub tray_opens: bool,
    /// The key of each of `HOTKEYS`, and whether another program has it.
    pub keys: [(Option<Key>, bool); 4],
    /// The one that waits for keys.
    pub listens: Option<usize>,
    /// More than one order is stored, and using one for all days removes the others.
    pub several: bool,
    /// The newest first, those made before a restore at the end.
    pub backups: Vec<Backup>, pub sync: Together,
    pub file: Option<Taken>, pub span: usize, pub trash: Vec<Gone>,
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

/// Themes that have colours for the desktop behind them.
fn follows(theme: usize) -> bool { matches!(theme, crate::theme::GLASS | crate::theme::LINE) }

pub fn page(s: &State, page: usize) -> Vec<Group<Act>> {
    let numbered = |names: &[&str]| names.iter().enumerate().map(|(i, n)| (n.to_string(), i)).collect::<Vec<_>>();
    let on = |on: bool, does: Act| Value::Switch(on, Some(does));
    let palette = |now: u8, does: &dyn Fn(u8) -> Act| Value::Colors((0..7).map(|c| (PALETTE[c as usize], c == now, does(c))).collect(), None);
    match page {
        START => vec![group("", vec![
            row("Windows 시작 시 자동 실행", on(s.start, Act::Start(!s.start))), row("달력 표시", on(s.visible, Act::Visible(!s.visible))), row("잠금", on(s.locked, Act::Locked(!s.locked))), row("화면 캡처 제외", on(s.shield, Act::Shield(!s.shield))),
        ])],
        LOOKS => {
            let t = &s.themes;
            let own = theme::KINDS.len() - 1;
            let shown = |kind: usize| t.kind == 0 || t.kind == kind;
            let mut all: Vec<_> = SHOWN.iter().enumerate().filter(|(_, n)| shown(theme::KIND[**n])).map(|(i, n)| (i, THEMES[*n].name.to_string(), t.worn.is_none() && *n == s.theme, Act::Theme(*n))).collect();
            if shown(own) { all.extend(t.own.iter().enumerate().map(|(i, (id, name))| (SHOWN.len() + i, name.clone(), t.worn == Some(i), Act::Own(id.clone())))) }
            let list = if all.is_empty() { row("내 테마", Value::Text("없음".into())) } else { row("", Value::Pictures(all, s.desktop)) };
            let key = |name: &str, does| (name.to_string(), panel::Look::Other, does);
            let mut keys = vec![key("새 테마", Act::NewTheme), key("사진으로 만들기", Act::PhotoTheme), key("가져오기", Act::TakeTheme)];
            if let Some((id, _)) = t.worn.and_then(|n| t.own.get(n)) {
                let drop = Act::DropTheme(id.clone());
                if s.ask.as_ref() == Some(&drop) { keys = vec![("삭제".into(), panel::Look::Warning, drop), key("취소", Act::Ask(None))] }
                else { keys.extend([key("편집", Act::EditTheme), key("삭제", Act::Ask(Some(drop.into())))]) }
            }
            vec![
                group("", vec![row("", Value::Days(theme::KINDS.iter().enumerate().map(|(i, n)| (n.to_string(), i == t.kind, Act::Themes(i))).collect()))]),
                group("", vec![list]),
                group("", vec![row("", Value::Foot(keys, ("매일 바꾸기".into(), t.daily, Act::Daily(!t.daily))))]),
            ]
        }
        SCREEN => {
            let mut rows = vec![
                row("지난 날", choice([("흐리게".to_string(), true), ("그대로".to_string(), false)], s.dim_past, Act::DimPast)),
                row("표시 주", choice(WEEKS.map(|n| (if n == 0 { "자동".into() } else { format!("{n}주") }, n)), s.weeks, Act::Weeks)),
                row("크기", Value::Buttons(numbered(&SIZE_NAMES).into_iter().map(|(n, i)| (n, Some(Act::Size(i)))).collect())),
            ];
            // One that the user made has these of its own
            if s.themes.worn.is_none() {
                rows.insert(1, row("강조색", Value::Colors(ACCENTS.iter().enumerate().map(|(i, h)| (swatch(*h, s.dark), s.accent == Some(i), Act::Accent(Some(i)))).collect(), Some(("자동".into(), s.accent.is_none(), Act::Accent(None))))));
                rows.insert(0, row("불투명도", Value::Slider { range: (s.least, 100, 1), now: s.dense, text: format!("{}%", s.dense), does: Act::Opacity, auto: Some(("자동".into(), s.opacity == 0, Act::Opacity(0))) }));
                rows.insert(0, row("배경 맞춤", Value::Switch(s.follow, follows(s.theme).then_some(Act::Follow(!s.follow)))));
            }
            vec![group("", rows)]
        }
        LETTERS => {
            let l = &s.letters;
            let size = |name: &str, range, now: u32, does| row(name, Value::Slider { range, now, text: format!("{now}%"), does, auto: None });
            let part = [("전체".to_string(), 0)].into_iter().chain(PARTS.iter().enumerate().map(|(i, n)| (n.to_string(), i + 1)));
            let on = |c: &Chosen| if l.part == 0 { l.chosen.iter().all(|o| o == c) } else { l.chosen[l.part - 1] == *c };
            vec![
                group("", vec![
                    size("전체 크기", TEXT, s.text, Act::Text), size("연월 크기", PART, l.sizes[0], Act::MonthText), size("날짜 크기", PART, l.sizes[1], Act::DayText), size("내용 크기", PART, l.sizes[2], Act::BodyText),
                    row("글꼴 적용", choice(part, l.part, Act::Part)),
                    row("글꼴 검색", Value::Field),
                    row("분류", choice(numbered(&KINDS), l.kind, Act::Kind)),
                ]),
                group("", vec![row("", Value::Faces(typeface::list(l.kind, &l.search, &l.installed, &l.stored).into_iter().map(|f| (on(&f.chosen), Act::Face(f.chosen.clone()), f)).collect()))]),
            ]
        }
        DAYS => vec![group("", vec![
            row("한 주의 시작", choice([("일요일".to_string(), 0), ("월요일".to_string(), 1)], s.week_start, Act::WeekStart)),
            row("토요일 색", choice([("빨강".to_string(), false), ("파랑".to_string(), true)], s.saturday_blue, Act::SaturdayBlue)),
            row("음력", choice([("끔".to_string(), 0), ("주요 날".to_string(), 1), ("모든 날".to_string(), 2)], s.lunar, Act::Lunar)),
            row("24절기", on(s.terms, Act::Terms(!s.terms))),
            row("주 번호", on(s.week_numbers, Act::WeekNumbers(!s.week_numbers))),
            row("D-day", on(s.ddays, Act::Ddays(!s.ddays))),
        ])],
        ENTRIES => vec![group("", vec![
            row("기본 색", palette(s.color, &Act::Color)),
            row("할 일 스티커", on(s.todos, Act::Todos(!s.todos))),
            row("지난 할 일 오늘로", on(s.overdue, Act::Overdue(!s.overdue))),
            row("알림", on(s.remind, Act::Remind(!s.remind))),
            row("다시 알림", choice(AGAIN.map(|n| (if n == 60 { "1시간".into() } else { format!("{n}분") }, n)), s.again, Act::Again)),
        ])],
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
                all.push(group("색", names.iter().map(|n| row(n, palette(s.duties.color(n), &|c| Act::DutyColor(n.clone(), c)))).collect()));
            }
            all
        }
        CONTROLS => vec![
            group("단축키", HOTKEYS.iter().enumerate().map(|(i, k)| {
                let (key, taken) = s.keys[i];
                let waits = s.listens == Some(i);
                row(k.0, Value::Key { name: key.map_or("끔".into(), |k| k.name()), taken, waits, does: Act::Listen((!waits).then_some(i)), off: Act::Key(i, None) })
            }).chain([row("검색", Value::Text("Ctrl + F".into()))]).collect()),
            group("마우스", vec![
                row("휠", choice([("한 주".to_string(), true), ("한 달".to_string(), false)], s.by_weeks, Act::ByWeeks)),
                row("빈 칸 클릭", choice([("한 번".to_string(), true), ("두 번".to_string(), false)], s.one_click, Act::OneClick)),
                row("날짜 미리 보기", on(s.peek, Act::Peek(!s.peek))),
            ]),
            group("작업 표시줄", vec![
                row("아이콘", choice([("오늘 날짜".to_string(), true), ("기본".to_string(), false)], s.tray_date, Act::TrayDate)),
                row("아이콘 클릭", choice([("작은 달력".to_string(), true), ("달력 표시".to_string(), false)], s.tray_opens, Act::TrayOpens)),
            ]),
        ],
        SYNC => {
            let t = &s.sync;
            let mut all = Vec::new();
            // While the browser is open it looks as it is going to be
            let shown = if t.signing { Service::Google } else { t.service };
            for (name, v) in [("Google Drive", Service::Google), ("폴더", Service::Folder), ("끔", Service::Off)] { if v != Service::Google || t.google { all.push((name.to_string(), shown == v, Act::Sync(v))) } }
            let mut place = vec![row("서비스", Value::Choice(all))];
            if t.signing { place.push(row("계정", Value::Noted("로그인 중".into(), ("취소".into(), Act::SignStop)))) }
            // Also while something else is used, as long as it is kept
            let account = (!t.account.is_empty() && !t.signing).then(|| row("계정", Value::Noted(t.account.clone(), ("연결 해제".into(), Act::SignOut))));
            match shown {
                _ if t.signing => return vec![group("저장 위치", place)],
                Service::Off => { place.extend(account); return vec![group("저장 위치", place)] }
                Service::Folder => place.push(row("폴더", Value::Noted(t.folder.clone(), ("변경".into(), Act::SyncFolder)))),
                Service::Google => {}
            }
            place.extend(account);
            let mut all = vec![group("저장 위치", place), group("동기화", vec![
                row("자동 동기화", on(t.auto, Act::SyncAuto(!t.auto))),
                row("마지막 동기화", if t.busy { Value::Text("동기화 중".into()) } else { Value::Noted(t.last.clone(), ("지금 동기화".into(), Act::SyncNow)) }),
                row("배터리 사용 중 동기화", on(t.battery, Act::SyncBattery(!t.battery))),
            ])];
            if let Some(w) = t.trouble { all[1].rows.insert(1, row("상태", if t.again { Value::Noted(w.into(), ("로그인".into(), Act::SignIn)) } else { Value::Text(w.into()) })) }
            if !t.devices.is_empty() { all.push(group("기기", t.devices.iter().map(|(name, at)| row(name, Value::Text(at.clone()))).collect())) }
            all
        }
        FILES => {
            let last = s.backups.iter().find(|c| c.before.is_none());
            let mut rows = Vec::new();
            if let Some(f) = s.file.as_ref().filter(|f| !f.done) {
                rows.push(row("가져오기", Value::Text(f.name.clone())));
                rows.push(row(&format!("새 항목 {}개{}", f.new, if f.known > 0 { format!(" · 중복 {}개", f.known) } else { String::new() }), Value::Buttons(vec![("취소".into(), Some(Act::Leave)), ("가져오기".into(), (f.new > 0).then_some(Act::TakeIn))])));
                if let Some((a, b)) = f.days { rows.push(row("기간", Value::Text(format!("{} ~ {}", date(a), date(b))))) }
                for (name, list) in [("제외", &f.left), ("변경", &f.altered)] {
                    if list.is_empty() { continue }
                    rows.push(row(name, Value::Text(format!("{}개", list.len()))));
                    rows.extend(list.iter().take(LISTED).map(|l| row(&l.date.map_or(l.title.clone(), |d| format!("{}  {}", date(d), l.title)), Value::Text(why(l.why).into()))));
                    if list.len() > LISTED { rows.push(row("", Value::Text(format!("외 {}개", list.len() - LISTED)))) }
                }
            } else {
                let choose = ("파일 선택".to_string(), Act::Import);
                rows.push(row("가져오기", match &s.file { Some(f) => Value::Noted(format!("{}개 완료", f.new), choose), None => Value::Buttons(vec![(choose.0, Some(choose.1))]) }));
            }
            rows.push(row("내보내기 기간", choice(numbered(&SPANS), s.span, Act::Span)));
            rows.push(row("내보내기", Value::Buttons(vec![("ICS".into(), Some(Act::Export { csv: false })), ("CSV".into(), Some(Act::Export { csv: true }))])));
            let mut all = vec![group("파일", rows), group("백업", vec![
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
        TRASH => {
            let empty = if s.ask == Some(Act::EmptyTrash) { Value::Confirm { no: ("취소".into(), Act::Ask(None)), yes: ("비우기".into(), Act::EmptyTrash) } }
                else if s.trash.is_empty() { Value::Text("비어 있음".into()) } else { Value::Buttons(vec![("비우기".into(), Some(Act::Ask(Some(Act::EmptyTrash.into()))))]) };
            vec![group("", [row(&if s.trash.is_empty() { "항목".to_string() } else { format!("항목 {}개", s.trash.len()) }, empty)].into_iter().chain(s.trash.iter().map(|t| {
                let when = match t.date { Some(d) => format!("{}{}", date(d), if t.repeats { " 반복" } else { "" }), None => "날짜 없음".into() };
                row(&t.title, Value::Noted(format!("{when} · {}일 남음", t.left), ("복원".into(), Act::BringBack(t.id.clone()))))
            })).collect())]
        }
        _ => vec![
            group("Playvas Calendar", vec![
            row("버전", Value::Text(s.version.clone())), row("라이선스", Value::Text("GPL-3.0".into())), row("글꼴", Value::Text("OFL 1.1".into())),
            row("소스 코드", Value::Buttons(vec![("GitHub".into(), Some(Act::Source))])),
        ])],
    }
}

pub fn compose(scale: f32, m: &dyn Measure, s: &State, chosen: usize, at: f32) -> Panel<Act> { compose_in((panel::SETTINGS.1 * scale).round(), scale, m, s, chosen, at) }
/// In a window that is only `h` pixels high.
pub fn compose_in(h: f32, scale: f32, m: &dyn Measure, s: &State, chosen: usize, at: f32) -> Panel<Act> {
    panel::settings(h, scale, m, panel::shade(s.dark), &PAGES, chosen, Act::Page, Act::Close, &page(s, chosen), match chosen { LETTERS => (1, 0), LOOKS => (1, 1), _ => (0, 0) }, at)
}
