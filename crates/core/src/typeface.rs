//! Typefaces that can be chosen for the calendar: free ones, which are fetched when they are chosen for the first time, and those of the computer.
use crate::find::find;
pub use crate::typeface_table::TYPEFACES;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Sans, Serif, Hand, /// Heavy or playful ones for a few words.
    Title, /// All letters are equally wide.
    Fixed }
/// A file of the makers of a typeface, fixed to one version of it.
#[derive(Clone, Copy, Debug)]
pub struct File { /// Below `SOURCE`
    pub at: &'static str, pub size: u32, pub sha256: &'static str }
/// `files` = the regular one, and the bold one if there is one.
#[derive(Clone, Copy, Debug)]
pub struct Typeface { pub kind: Kind, pub name: &'static str, pub latin: &'static str, pub files: &'static [File] }
pub const SOURCE: &str = "raw.githubusercontent.com";
impl Typeface {
    pub fn size(&self) -> u32 { self.files.iter().map(|f| f.size).sum() }
}
impl File {
    /// Name of the file on this computer. Another version of it gets another one.
    pub fn name(&self) -> String { let last = self.at.rsplit('/').next().unwrap_or_default(); let (stem, kind) = last.rsplit_once('.').unwrap_or((last, "ttf")); format!("{stem}-{}.{kind}", &self.sha256[..8]) }
}

/// Parts of the calendar with a typeface of their own.
pub const PARTS: [&str; 3] = ["연월", "날짜", "내용"];
pub const MONTH: usize = 0;
pub const DAY: usize = 1;
pub const BODY: usize = 2;

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub enum Chosen { /// As the theme has it.
    #[default]
    Theme, Pretendard, /// Position in `TYPEFACES`
    Free(usize), /// One of the computer.
    Windows(String) }
impl Chosen {
    /// As it is stored. The position in the table may change, so the name stands for it.
    pub fn code(&self) -> String {
        match self { Chosen::Theme => String::new(), Chosen::Pretendard => "pretendard".into(), Chosen::Free(n) => format!("free:{}", TYPEFACES[*n].latin), Chosen::Windows(n) => format!("windows:{n}") }
    }
    pub fn read(code: &str) -> Chosen {
        match code.split_once(':') {
            Some(("free", name)) => TYPEFACES.iter().position(|t| t.latin == name).map_or(Chosen::Theme, Chosen::Free),
            Some(("windows", name)) if !name.is_empty() => Chosen::Windows(name.into()),
            _ if code == "pretendard" => Chosen::Pretendard,
            _ => Chosen::Theme,
        }
    }
}
/// The typeface in which the name of one is written in the list.
#[derive(Clone, PartialEq, Debug)]
pub enum Sample { Pretendard, Free(usize), Windows(String) }

/// A typeface of the computer. `other` = its name in English. `korean` = it has Korean letters.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Installed { pub name: String, pub other: String, pub korean: bool }
/// Where the files of a free typeface are.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stored { #[default] Away, Here, Coming, Failed }

pub const KINDS: [&str; 7] = ["전체", "고딕", "명조", "손글씨", "제목", "고정폭", "내 PC"];
const OWN: usize = 6;
fn is(kind: Kind, shown: usize) -> bool { shown == 0 || shown == match kind { Kind::Sans => 1, Kind::Serif => 2, Kind::Hand => 3, Kind::Title => 4, Kind::Fixed => 5 } }

/// A line of the list.
#[derive(Clone, PartialEq, Debug)]
pub struct Line { pub chosen: Chosen, pub name: String, /// Its other name, or what is about to happen with its files.
    pub note: String, pub sample: Sample }

fn plain(s: &str) -> String { s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect() }
/// The typefaces of a kind (position in `KINDS`) with all words of a search in one of their names.
pub fn list(kind: usize, search: &str, installed: &[Installed], stored: &[Stored]) -> Vec<Line> {
    // Written with and without spaces, a name is the same
    let fits = |names: [&str; 2]| { let all = names.join(" "); search.trim().is_empty() || find(&all, search).is_some() || plain(&all).contains(&plain(search)) };
    let same = |i: &Installed, t: &Typeface| [&i.name, &i.other].into_iter().any(|n| plain(n) == plain(t.name) || plain(n) == plain(t.latin));
    let mut out = Vec::new();
    if kind == 0 && search.trim().is_empty() { out.push(Line { chosen: Chosen::Theme, name: "테마 기본".into(), note: String::new(), sample: Sample::Pretendard }) }
    if kind < 2 && fits(["프리텐다드", "Pretendard"]) { out.push(Line { chosen: Chosen::Pretendard, name: "프리텐다드".into(), note: "Pretendard".into(), sample: Sample::Pretendard }) }
    if kind != OWN {
        for (n, t) in TYPEFACES.iter().enumerate().filter(|(_, t)| is(t.kind, kind) && fits([t.name, t.latin])) {
            // It need not be fetched where the computer has it
            let own = installed.iter().find(|i| same(i, t));
            let note = match (own, stored.get(n).copied().unwrap_or_default()) {
                (Some(_), _) | (_, Stored::Here) => t.latin.to_string(),
                (_, Stored::Away) => format!("받기 {:.1} MB", (t.size() as f32 / 1e6).max(0.1)),
                (_, Stored::Coming) => "받는 중".into(),
                (_, Stored::Failed) => "받기 실패".into(),
            };
            out.push(Line { chosen: own.map_or(Chosen::Free(n), |i| Chosen::Windows(i.name.clone())), name: t.name.into(), note, sample: Sample::Free(n) });
        }
    }
    if kind == 0 || kind == OWN {
        let mut own: Vec<&Installed> = installed.iter().filter(|i| fits([&i.name, &i.other]) && (kind == OWN || !TYPEFACES.iter().any(|t| same(i, t)))).collect();
        // Those with Korean letters come first
        own.sort_by(|a, b| (!a.korean, plain(&a.name)).cmp(&(!b.korean, plain(&b.name))));
        out.extend(own.into_iter().map(|i| Line { chosen: Chosen::Windows(i.name.clone()), name: i.name.clone(), note: if i.other == i.name { String::new() } else { i.other.clone() }, sample: Sample::Windows(i.name.clone()) }));
    }
    out
}
