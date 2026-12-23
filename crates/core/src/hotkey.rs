//! Keys that work in every program.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Key { pub control: bool, pub alt: bool, pub shift: bool, /// Number that Windows has for the key.
    pub code: u16 }

/// The first of the twelve function keys.
const F1: u16 = 0x70;

impl Key {
    const fn standard(letter: u8) -> Key { Key { control: true, alt: true, shift: false, code: letter as u16 } }
    /// Whether it can be used in every program without taking a key that others need, such as Ctrl+C.
    pub fn usable(&self) -> bool {
        let held = self.control as u8 + self.alt as u8 + self.shift as u8;
        match self.code { 0x30..=0x39 | 0x41..=0x5a => held >= 2, F1..=0x7b => held >= 1 && *self != (Key { alt: true, code: F1 + 3, ..Default::default() }), _ => false }
    }
    /// `Ctrl + Alt + N`
    pub fn name(&self) -> String {
        let last = match self.code { F1..=0x7b => format!("F{}", self.code - F1 + 1), c => char::from_u32(c as u32).unwrap_or('?').to_string() };
        [(self.control, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")].iter().filter(|h| h.0).map(|h| h.1).chain([&*last]).collect::<Vec<_>>().join(" + ")
    }
    /// For the settings: `ctrl+alt+78`.
    pub fn stored(key: Option<Key>) -> String {
        let Some(k) = key else { return "off".into() };
        [(k.control, "ctrl+"), (k.alt, "alt+"), (k.shift, "shift+")].iter().filter(|h| h.0).map(|h| h.1).collect::<String>() + &k.code.to_string()
    }
    /// `None` when the text is no key and not `off` either.
    pub fn read(text: &str) -> Option<Option<Key>> {
        if text == "off" { return Some(None) }
        let mut k = Key::default();
        for part in text.split('+') { match part { "ctrl" => k.control = true, "alt" => k.alt = true, "shift" => k.shift = true, n => k.code = n.parse().ok()? } }
        k.usable().then_some(Some(k))
    }
}

pub const QUICK: usize = 0;
pub const SHOW: usize = 1;
pub const FRONT: usize = 2;
pub const VEIL: usize = 3;
/// Name, the setting it is stored in, and the key it has at first.
pub const HOTKEYS: [(&str, &str, Key); 4] = [
    ("빠른 입력", "key_quick", Key::standard(b'N')),
    ("달력 표시", "key_show", Key::standard(b'C')),
    ("앞으로 가져오기", "key_front", Key::standard(b'V')),
    ("가리기", "key_veil", Key::standard(b'G')),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_are_named_stored_and_read_back() {
        assert_eq!(HOTKEYS.map(|h| h.2.name()), ["Ctrl + Alt + N", "Ctrl + Alt + C", "Ctrl + Alt + V", "Ctrl + Alt + G"]);
        let f = Key { shift: true, code: 0x7b, ..Default::default() };
        assert_eq!(f.name(), "Shift + F12");
        for k in HOTKEYS.iter().map(|h| Some(h.2)).chain([Some(f), None]) { assert_eq!(Key::read(&Key::stored(k)), Some(k)) }
        for wrong in ["", "ctrl", "ctrl+67", "78", "ctrl+alt+x", "ctrl+alt+13", "115"] { assert_eq!(Key::read(wrong), None, "{wrong}") }
    }
    #[test]
    fn keys_of_other_programs_stay_free() {
        let key = |control, alt, shift, code| Key { control, alt, shift, code };
        for k in [key(true, false, false, 0x43), key(false, true, false, 0x73), key(false, false, true, 0x41), key(false, false, false, 0x70), key(true, true, false, 0x2e), key(true, true, false, 0)] { assert!(!k.usable(), "{k:?}") }
        for k in [key(true, false, true, 0x43), key(true, false, false, 0x73), key(false, true, true, 0x39)] { assert!(k.usable(), "{k:?}") }
    }
}
