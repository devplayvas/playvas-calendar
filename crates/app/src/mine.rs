//! Themes: the one that is used, those that the user made, and another one every day.
use crate::{app::App, files, maker, settings, system::message};
use playvas_calendar_core::{date::Date, layout::Options, own::{self, Own, is_photo}, settings::Themes, theme::{SHOWN, THEMES, Theme}, tone::{self, Seen}};
use playvas_calendar_render::Picture;
use playvas_calendar_store::Made;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

/// A picture is stored as large as it is needed on most screens.
const LARGE: u32 = 1440;
/// Larger files are no pictures of a camera.
const LARGEST: u64 = 80 << 20;

pub struct Kept { pub id: String, pub name: String, pub own: Own }
pub struct Mine {
    all: RefCell<Vec<Kept>>,
    /// The one that is used. `None` = one of `THEMES`
    worn: RefCell<Option<String>>,
    /// The one that is being made.
    tried: RefCell<Option<Own>>,
    /// Colours of the one that is seen, and those without anything shining through.
    colors: Cell<Option<[Theme; 2]>>,
    /// The picture that is loaded.
    photo: RefCell<Option<String>>,
    folder: PathBuf,
    /// Day of the last change, while there is another one every day.
    turned: Cell<Option<i32>>,
}
impl Mine { pub fn new(folder: PathBuf) -> Mine { Mine { all: Default::default(), worn: Default::default(), tried: Default::default(), colors: Default::default(), photo: Default::default(), folder, turned: Default::default() } } }

impl App {
    fn stored(&self, key: &str) -> Option<String> { self.store.borrow().setting(key).ok().flatten() }
    /// Reads them again. `clean` = no theme is being made, so that pictures without one can go.
    pub fn read_mine(&self, clean: bool) {
        let r = self.store.borrow().themes();
        let made = match r { Ok(t) => { if clean { self.clean_photos(&t) } t } Err(e) => { eprintln!("themes not read: {e}"); Vec::new() } };
        let m = &self.mine;
        m.all.replace(made.into_iter().map(|t| Kept { id: t.id, name: t.name, own: Own::read(&t.value) }).collect());
        m.worn.replace(self.stored("own").filter(|id| m.all.borrow().iter().any(|t| t.id == *id)));
        m.turned.set(self.stored("daily").and_then(|d| d.parse().ok()).filter(|d| *d != 0));
        self.settle();
    }
    /// Removes copies of pictures that no theme has: the program ended while one was made.
    fn clean_photos(&self, all: &[Made]) {
        let used: Vec<String> = all.iter().filter_map(|t| Some(Own::read(&t.value).photo?.0)).collect();
        for f in std::fs::read_dir(&self.mine.folder).into_iter().flatten().flatten() {
            let Ok(name) = f.file_name().into_string() else { continue };
            if (is_photo(&name) && !used.contains(&name) || name == "new.part") && let Err(e) = std::fs::remove_file(f.path()) { eprintln!("picture not removed: {e}") }
        }
    }
    /// Works out the colours and loads the picture of the theme that is seen.
    fn settle(&self) {
        let m = &self.mine;
        let own = m.tried.borrow().clone().or_else(|| { let worn = m.worn.borrow(); m.all.borrow().iter().find(|t| Some(&t.id) == worn.as_ref()).map(|t| t.own.clone()) });
        let mut photo = own.as_ref().and_then(|o| Some(o.picture()?.0.clone()));
        let wanted = photo.is_some();
        if *m.photo.borrow() != photo {
            let read = photo.as_ref().and_then(|p| self.photo(p, LARGE));
            if read.is_none() { photo = None }
            self.canvas.set_photo(read);
            m.photo.replace(photo.clone());
        }
        // Without its picture nothing may shine through
        m.colors.set(own.as_ref().map(|o| [o.dressed(None, wanted && photo.is_none()), o.dressed(None, true)]));
        self.dress_changed();
    }
    fn photo(&self, name: &str, most: u32) -> Option<Picture> {
        if !is_photo(name) { return None }
        self.canvas.load(&self.mine.folder.join(name), most).inspect_err(|e| eprintln!("picture not read: {e}")).ok()
    }
    /// The files of all pictures that themes have, and where they are.
    pub fn photos(&self) -> (PathBuf, Vec<String>) { (self.mine.folder.clone(), self.mine.all.borrow().iter().filter_map(|t| Some(t.own.photo.as_ref()?.0.clone())).collect()) }
    pub fn own_colors(&self, solid: bool) -> Option<Theme> { self.mine.colors.get().map(|c| c[solid as usize]) }
    /// Shows one that is not stored, or again the one that is used.
    pub fn try_own(&self, own: Option<&Own>) { self.mine.tried.replace(own.cloned()); self.settle(); self.recolor() }

    /// Uses one of `THEMES`.
    pub fn wear(&self, n: usize) {
        self.mine.worn.replace(None);
        self.save("own", "");
        self.settle();
        self.set_theme(n);
    }
    /// Uses one that the user made.
    pub fn wear_own(&self, id: &str) {
        if !self.mine.all.borrow().iter().any(|t| t.id == id) { return }
        self.mine.worn.replace(Some(id.into()));
        self.save("own", id);
        self.settle();
        self.recolor();
    }
    /// The one that is used, if the user made it.
    pub fn worn_own(&self) -> Option<(String, String, Own)> {
        let worn = self.mine.worn.borrow();
        self.mine.all.borrow().iter().find(|t| Some(&t.id) == worn.as_ref()).map(|t| (t.id.clone(), t.name.clone(), t.own.clone()))
    }
    /// A name that none of them has.
    pub fn free_name(&self) -> String { let all = self.mine.all.borrow(); (1..).map(|n| format!("내 테마 {n}")).find(|n| all.iter().all(|t| t.name != *n)).unwrap_or_default() }
    /// Stores one and uses it. `id` = the one that was changed.
    pub fn keep_own(&self, id: Option<String>, name: String, own: Own) -> Result<(), String> {
        let r = { let s = self.store.borrow(); id.map_or_else(|| s.fresh_id(), Ok).and_then(|id| { s.keep_theme(&Made { id: id.clone(), name: name.clone(), value: own.write() })?; Ok(id) }) };
        let id = r.map_err(|e| format!("테마 저장 실패\n{e}"))?;
        let before = {
            let mut all = self.mine.all.borrow_mut();
            match all.iter_mut().find(|t| t.id == id) {
                Some(t) => std::mem::replace(t, Kept { id: id.clone(), name, own }).own.photo,
                None => { all.push(Kept { id: id.clone(), name, own }); None }
            }
        };
        self.wear_own(&id);
        self.sync_soon();
        if let Some((file, _)) = before { self.forget_photo(&file) }
        Ok(())
    }
    pub fn drop_own(&self, id: &str) {
        let r = self.store.borrow().drop_theme(id);
        if let Err(e) = r { return message(None, &format!("테마 삭제 실패\n{e}")) }
        self.sync_soon();
        let gone = { let mut all = self.mine.all.borrow_mut(); all.iter().position(|t| t.id == id).map(|n| all.remove(n)) };
        let n = self.theme_number();
        if self.mine.worn.borrow().as_deref() == Some(id) { self.wear(n) } else { self.settle() }
        if let Some((file, _)) = gone.and_then(|t| t.own.photo) { self.forget_photo(&file) }
    }
    /// Removes a picture that no theme has.
    pub fn forget_photo(&self, file: &str) {
        if !is_photo(file) || self.mine.all.borrow().iter().any(|t| t.own.photo.as_ref().is_some_and(|p| p.0 == file)) { return }
        if let Err(e) = std::fs::remove_file(self.mine.folder.join(file)) { eprintln!("picture not removed: {e}") }
    }
    /// Makes a copy of a picture for a theme, not larger than needed.
    pub fn new_photo(&self, from: &Path) -> Result<(String, Seen), String> {
        let fail = |e: &dyn std::fmt::Display| format!("사진을 열 수 없음\n{e}");
        if std::fs::metadata(from).map_err(|e| fail(&e))?.len() > LARGEST { return Err("파일이 너무 큼".into()) }
        let picture = self.canvas.load(from, LARGE).map_err(|e| fail(&e))?;
        let seen = tone::look(&picture.sample(48).map_err(|e| fail(&e))?).ok_or("사진을 열 수 없음")?;
        let name = format!("{}.jpg", self.store.borrow().fresh_id().map_err(|e| fail(&e))?);
        let store = |e: &dyn std::fmt::Display| format!("사진 저장 실패\n{e}");
        std::fs::create_dir_all(&self.mine.folder).map_err(|e| store(&e))?;
        let to = self.mine.folder.join(&name);
        if let Err(e) = self.canvas.save_photo(&picture, &to) { let _ = std::fs::remove_file(&to); return Err(store(&e)) }
        Ok((name, seen))
    }
    /// Takes a theme from a file and uses it.
    pub fn take_own(&self, from: &Path) -> Result<(), String> {
        let bytes = files::bytes(from)?;
        let (name, mut own, picture) = own::unpack(&bytes).ok_or("테마 파일이 아님")?;
        let had = own.photo.take().is_some();
        if had && !picture.is_empty() {
            // Through a file, so that it is looked at and written anew like any other picture
            let part = self.mine.folder.join("new.part");
            let written = std::fs::create_dir_all(&self.mine.folder).and_then(|_| std::fs::write(&part, picture)).map_err(|e| format!("사진 저장 실패\n{e}"));
            let photo = written.and_then(|_| self.new_photo(&part));
            let _ = std::fs::remove_file(&part);
            own.photo = Some(photo?);
        } else if own.base == own::Base::Photo { own.base = own::Base::Plain }
        let file = own.photo.as_ref().map(|p| p.0.clone());
        let name = if name.is_empty() { self.free_name() } else { name };
        let r = self.keep_own(None, name, own);
        if r.is_err() && let Some(f) = file { self.forget_photo(&f) }
        r
    }
    /// A theme as a file.
    pub fn pack_own(&self, name: &str, own: &Own) -> Result<Vec<u8>, String> {
        let picture = match own.picture() { Some(p) if is_photo(&p.0) => Some(std::fs::read(self.mine.folder.join(&p.0)).map_err(|e| format!("사진을 열 수 없음\n{e}"))?), _ => None };
        Ok(own::pack(name, own, picture.as_deref()))
    }

    pub fn set_daily(&self, on: bool, today: Date) {
        self.mine.turned.set(on.then_some(today.number()));
        self.save("daily", &self.mine.turned.get().unwrap_or(0).to_string());
    }
    /// The next theme on another day. Those that the user made come after the others.
    pub fn turn_theme(&self, today: Date) {
        if self.mine.turned.get().is_none_or(|d| d == today.number()) { return }
        self.set_daily(true, today);
        let next = {
            let (all, worn) = (self.mine.all.borrow(), self.mine.worn.borrow());
            let now = match all.iter().position(|t| Some(&t.id) == worn.as_ref()) { Some(i) => SHOWN.len() + i, None => SHOWN.iter().position(|n| *n == self.theme_number()).unwrap_or(0) };
            let next = (now + 1) % (SHOWN.len() + all.len());
            SHOWN.get(next).copied().ok_or_else(|| all[next - SHOWN.len()].id.clone())
        };
        match next { Ok(n) => self.wear(n), Err(id) => self.wear_own(&id) }
    }
    pub fn themes(&self) -> Themes {
        let (all, worn) = (self.mine.all.borrow(), self.mine.worn.borrow());
        Themes { kind: 0, own: all.iter().map(|t| (t.id.clone(), t.name.clone())).collect(), worn: all.iter().position(|t| Some(&t.id) == worn.as_ref()), daily: self.mine.turned.get().is_some() }
    }
    /// The calendar in every theme, for the settings.
    pub fn pictures(&self, scale: f32) -> Vec<Picture> {
        let data = self.data.borrow();
        let draw = |t: Theme| { let o: Options = self.options(&t); self.canvas.small_calendar(&self.fonts, &data.content, scale, &t, &o).inspect_err(|e| eprintln!("small calendar: {e}")).ok() };
        let mut out: Vec<Picture> = SHOWN.iter().map_while(|n| draw(self.dressed(*n, 0))).collect();
        if out.len() < THEMES.len() { return out }
        for t in self.mine.all.borrow().iter() {
            let before = t.own.picture().map(|p| self.canvas.set_photo(self.photo(&p.0, 300)));
            let seen = self.high_contrast().unwrap_or_else(|| t.own.dressed(None, t.own.picture().is_some() && !self.canvas.has_photo()));
            let picture = draw(self.with_faces(seen));
            if let Some(b) = before { self.canvas.set_photo(b); }
            let Some(p) = picture else { break };
            out.push(p);
        }
        out
    }
    /// Opens the window in which a theme is made. The settings make room for it, and come back afterwards.
    pub fn make_theme(&self, own: Own, of: Option<(String, String)>, fresh: Option<String>) {
        settings::close();
        if let Err(e) = maker::open(self, own, of, fresh.clone()) {
            if let Some(f) = fresh { self.forget_photo(&f) }
            message(None, &format!("테마 만들기를 열 수 없음\n{e}"))
        }
    }
}
