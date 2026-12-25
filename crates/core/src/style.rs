//! How the user wants an entry or a day to look.
use crate::{layout::Weight, theme::{PALETTE, contrast, vivid}};
use unicode_segmentation::UnicodeSegmentation;

/// The colours that can be chosen, in two rows of twelve.
pub const COLORS: [u32; 24] = [
    0xffffff, 0xd5dae2, 0x8b95a3, 0x1b1f26, 0xff6b5e, 0xe8412f, 0xb3221a, 0xff9d3d, 0xf5c518, 0xffe27a, 0x9bd86a, 0x3fae5a,
    0x17806d, 0x4fd0c4, 0x4aa8ff, 0x2f6fe0, 0x27408f, 0x8f7bff, 0x7a3fd1, 0xe66bd6, 0xff8fb3, 0xd43a77, 0xb98a5a, 0x6b4a2f];
/// The first colour of a marker.
pub const YELLOW: u32 = 0xffe27a;

/// What is drawn around a title.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Form { /// As the calendar draws an entry of this kind.
    #[default] Usual, /// Only the text.
    Plain, Bar, Marker, Full }
impl Form { pub const ALL: [(Form, &str); 5] = [(Form::Usual, "기본"), (Form::Plain, "없음"), (Form::Bar, "막대"), (Form::Marker, "형광펜"), (Form::Full, "채움")]; }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Size { Small, #[default] Normal, Large }
impl Size {
    pub const ALL: [(Size, &str); 3] = [(Size::Small, "작게"), (Size::Normal, "보통"), (Size::Large, "크게")];
    /// Stays within the line, which is 1.6 times as high as the text.
    pub fn factor(self) -> f32 { match self { Size::Small => 0.86, Size::Normal => 1.0, Size::Large => 1.2 } }
}

/// The look of one entry. A colour that is `None` follows the entry.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Style { pub form: Form, pub ink: Option<u32>, pub back: Option<u32>, pub bold: bool, pub strike: bool, pub size: Size }

/// What stands around and in a title. Colours of `paper` are drawn as they are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Worn { /// In the usual way for an entry of this kind.
    Usual, Plain, Bar, /// Colour behind the title alone, or behind the whole line, and that of the text on it.
    Marker(u32, u32), Full(u32, u32) }

const FORMS: [(Form, &str); 4] = [(Form::Plain, "plain"), (Form::Bar, "bar"), (Form::Marker, "marker"), (Form::Full, "full")];
impl Style {
    /// As it is stored. Nothing for the usual look.
    pub fn code(&self) -> String {
        let mut out: Vec<String> = FORMS.iter().filter(|f| f.0 == self.form).map(|f| f.1.into()).collect();
        for (name, c) in [("ink", self.ink), ("back", self.back)] { if let Some(c) = c { out.push(format!("{name}={c:06x}")) } }
        for (name, on) in [("bold", self.bold), ("strike", self.strike), ("small", self.size == Size::Small), ("large", self.size == Size::Large)] { if on { out.push(name.into()) } }
        out.join(" ")
    }
    /// Words that are not known are left out: they may come from a newer version.
    pub fn from_code(code: &str) -> Style {
        let mut s = Style::default();
        for word in code.split_whitespace() {
            if let Some(f) = FORMS.iter().find(|f| f.1 == word) { s.form = f.0; continue }
            match word.split_once('=') {
                Some((name, c)) => { let c = Some(c).filter(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|c| u32::from_str_radix(c, 16).ok()); match name { "ink" => s.ink = c, "back" => s.back = c, _ => {} } }
                None => match word { "bold" => s.bold = true, "strike" => s.strike = true, "small" => s.size = Size::Small, "large" => s.size = Size::Large, _ => {} },
            }
        }
        s
    }
    /// The same in another form, without colours that would not be seen in it. A marker is yellow at first.
    pub fn formed(self, form: Form) -> Style {
        let back = match form { Form::Usual | Form::Plain => None, Form::Marker => self.back.or(Some(YELLOW)), _ => self.back };
        Style { form, back, ink: self.ink.filter(|_| form != Form::Usual), ..self }
    }
    /// The same with another colour behind it. Where none would be behind the title it becomes a marker.
    pub fn backed(self, back: Option<u32>) -> Style {
        let unseen = matches!(self.form, Form::Plain | Form::Usual);
        Style { back, form: if back.is_some() && unseen { Form::Marker } else { self.form }, ..self }
    }
    /// `color` = that of the entry, in the palette.
    pub fn worn(&self, color: u8) -> Worn {
        let on = |back: u32| (back, self.ink.unwrap_or(on(back)));
        match self.form {
            // Coloured words are read more easily without another colour behind them
            Form::Usual if self.ink.is_some() => Worn::Bar,
            Form::Usual => Worn::Usual,
            Form::Plain => Worn::Plain,
            Form::Bar => Worn::Bar,
            Form::Marker => { let (a, b) = on(self.back.unwrap_or(vivid(color))); Worn::Marker(a, b) }
            Form::Full => { let (a, b) = self.solid(color); Worn::Full(a, b) }
        }
    }
    /// Colours of an entry over several days, which is always filled, and of its text.
    pub fn solid(&self, color: u8) -> (u32, u32) { let back = self.back.unwrap_or(PALETTE[color as usize % 7]); (back, self.ink.unwrap_or(on(back))) }
    /// `usual` = the weight without a choice.
    pub fn weight(&self, usual: Weight) -> Weight { if self.bold { Weight::Bold } else { usual } }
}
/// Text that can be read on a colour.
pub fn on(back: u32) -> u32 { [0xffffff, 0x1b1f26].into_iter().find(|c| contrast(*c, back) >= 4.5).unwrap_or(0) }

/// Puts a look in front of those that were used last.
pub fn used(last: &[Style], new: Style) -> Vec<Style> {
    if new == Style::default() { return last.to_vec() }
    std::iter::once(new).chain(last.iter().copied().filter(|s| *s != new)).take(RECENT).collect()
}
pub const RECENT: usize = 5;

/// Colour of a day. `part` = how much of what can still be read through, in percent.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Wash { pub color: u32, pub part: u8 }
/// Percent of a new colour, and the range that can be chosen.
pub const PART: u8 = 60;
pub const PARTS: (u32, u32, u32) = (10, 100, 5);

/// What the user put on a day.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Decor { pub wash: Option<Wash>, /// One emoji, or nothing.
    pub sticker: String }
impl Decor { pub fn is_empty(&self) -> bool { self.wash.is_none() && self.sticker.is_empty() } }
/// The days it is for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Every { #[default] Once = 0, Month = 1, Year = 2 }
impl Every {
    pub const ALL: [Every; 3] = [Every::Once, Every::Month, Every::Year];
    pub fn from_number(n: u8) -> Option<Every> { Every::ALL.into_iter().find(|e| *e as u8 == n) }
}
/// The last sign of what was written, as a sticker. Letters and digits are none.
pub fn sticker(text: &str) -> Option<&str> {
    text.graphemes(true).rfind(|g| !g.trim().is_empty() && (!g.chars().any(char::is_alphanumeric) || g.contains('\u{20e3}')) && !g.is_ascii() && !g.contains('\u{fffd}') && !g.chars().any(char::is_control))
}
pub const STICKERS: [&str; 24] = ["🎂", "🎁", "🎄", "❤️", "⭐", "🎉", "✈️", "🏖️", "🏠", "🚗", "🏥", "💊", "💰", "💳", "📚", "✏️", "🏃", "⚽", "🍽️", "☕", "🍺", "🎬", "🎵", "🐶"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_survives_the_way_there_and_back() {
        for (form, _) in Form::ALL { for ink in [None, Some(0), Some(0xffe27a)] { for back in [None, Some(0xffffff), Some(0x00000a)] { for n in 0..4 { for (size, _) in Size::ALL {
            let s = Style { form, ink, back, bold: n & 1 > 0, strike: n & 2 > 0, size };
            assert_eq!(Style::from_code(&s.code()), s, "{:?}", s.code());
        } } } } }
        assert_eq!(Style::default().code(), "");
        assert_eq!(Style::from_code("marker glow ink=zz back=+12345 ink=12 edge=ffffff bold"), Style { form: Form::Marker, bold: true, ..Style::default() });
    }
    #[test]
    fn text_can_be_read_on_every_colour() {
        for c in COLORS.into_iter().chain(PALETTE).chain((0..7).map(vivid)).chain((0..4096).map(|n: u32| (n >> 8) * 0x11_0000 + (n >> 4 & 15) * 0x1100 + (n & 15) * 0x11)) { assert!(contrast(on(c), c) >= 4.5, "{c:06x} {:.2}", contrast(on(c), c)) }
    }
    #[test]
    fn a_colour_is_always_seen() {
        let s = Style::default();
        assert_eq!((s.backed(None).form, s.formed(Form::Bar).backed(Some(1)).form), (Form::Usual, Form::Bar));
        assert_eq!((s.backed(Some(1)).form, s.formed(Form::Plain).backed(Some(1)).form), (Form::Marker, Form::Marker));
        let all = Style { ink: Some(1), back: Some(2), bold: true, ..s.formed(Form::Full) };
        assert_eq!((all.formed(Form::Usual), all.formed(Form::Plain)), (Style { bold: true, ..s }, Style { form: Form::Plain, back: None, ..all }));
        assert_eq!((s.formed(Form::Marker).back, s.formed(Form::Full).back, s.formed(Form::Marker).formed(Form::Full).back), (Some(YELLOW), None, Some(YELLOW)));
    }
    #[test]
    fn one_sign_is_a_sticker() {
        for (text, one) in [("🎂🦊", Some("🦊")), ("👨‍👩‍👧 ", Some("👨‍👩‍👧")), ("🇰🇷", Some("🇰🇷")), ("👍🏽a", Some("👍🏽")), ("3️⃣", Some("3️⃣")), ("가", None), ("ab 1", None), ("", None), ("!?", None), ("★", Some("★"))] { assert_eq!(sticker(text), one, "{text}") }
        assert!(STICKERS.iter().all(|s| sticker(s) == Some(s)));
    }
    #[test]
    fn the_last_looks_come_first() {
        let s = |c| Style { ink: Some(c), ..Style::default() };
        let all = (0..8).fold(Vec::new(), |l, c| used(&l, s(c)));
        assert_eq!(all, [7, 6, 5, 4, 3].map(s));
        assert_eq!((used(&all, s(5)), used(&all, Style::default())), ([5, 7, 6, 4, 3].map(s).to_vec(), all));
    }
}
