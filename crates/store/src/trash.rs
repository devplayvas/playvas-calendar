//! What was removed and can still be brought back.
use crate::*;

/// Days that removed entries are kept.
pub const KEPT: i64 = 30;
const DAY: i64 = 86_400_000;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Trashed {
    pub id: String,
    pub title: String,
    /// `None` = it never had a day.
    pub date: Option<Date>,
    /// All days of an entry that repeats.
    pub repeats: bool,
    pub color: Option<u8>,
    /// Days until it is gone for good.
    pub left: i64,
}

/// Removed entries, days taken out of a repeating entry that is still there, and what goes with either.
/// Days that were left out from the beginning have no title.
const ENTRIES: &str = "((deleted = 1 AND title <> '' AND NOT EXISTS (SELECT 1 FROM entry s WHERE s.id = entry.series AND s.repeat IS NOT NULL)) OR (deleted = 2 AND title <> '' AND EXISTS (SELECT 1 FROM entry s WHERE s.id = entry.series AND s.deleted = 0)))";

impl Store {
    /// The last removed first.
    pub fn trash(&self) -> Result<Vec<Trashed>> { self.trash_at(self.now()) }
    fn trash_at(&self, now: i64) -> Result<Vec<Trashed>> {
        let since = now - KEPT * DAY;
        let mut out: Vec<(i64, Trashed)> = self.db.prepare_cached(&format!("SELECT id, title, day, repeat IS NOT NULL, color, changed FROM entry WHERE {ENTRIES} AND changed > ?1
            UNION ALL SELECT id, title, NULL, 0, color, changed FROM todo WHERE deleted = 1 AND title <> '' AND changed > ?1"))?
            .query_map([since], |r| {
                let changed: i64 = r.get(5)?;
                Ok((changed, Trashed { id: r.get(0)?, title: r.get(1)?, date: r.get::<_, Option<i32>>(2)?.map(Date::from_number), repeats: r.get(3)?, color: r.get(4)?, left: (changed - since + DAY - 1).div_euclid(DAY).min(KEPT) }))
            })?.collect::<Result<_>>()?;
        out.sort_by(|a, b| (b.0, a.1.date, &a.1.id).cmp(&(a.0, b.1.date, &b.1.id)));
        Ok(out.into_iter().map(|t| t.1).collect())
    }
    /// Brings one back, with the changed days that were removed together with it.
    pub fn bring_back(&mut self, t: &Trashed) -> Result<bool> {
        let Some(date) = t.date else { return self.act(None, |w| w.todo(&t.id, |t| if t.state == State::Deleted { t.state = State::Live })) };
        let days = self.rows("series = ?1 AND deleted = 1 AND changed = (SELECT changed FROM entry WHERE id = ?1)", [&t.id])?;
        self.act((date, date), |w| {
            let Some(r) = w.get(&t.id)?.filter(|r| matches!(r.state, State::Deleted | State::Skipped)) else { return Ok(()) };
            for mut d in days {
                // Its text was cleared before: it has that of the others
                if d.line.title.is_empty() { d.line.title = r.line.title.clone(); d.line.remind = r.line.remind.clone(); d.more = More { until: d.more.until, sign: d.more.sign, ..r.more.clone() } }
                w.put(Row { state: State::Live, ..d })?;
            }
            w.put(Row { state: State::Live, ..r })?;
            Ok(())
        })
    }
    /// Forgets what was removed: everything, or only what is older than it is kept.
    /// The rows stay without their text, as other computers have to learn that they are gone. What is only old
    /// is forgotten by each computer for itself: the clock of one that is wrong would clear the trash of all.
    pub fn clear_trash(&mut self, all: bool) -> Result<()> { self.clear_trash_at(self.now(), all) }
    fn clear_trash_at(&mut self, now: i64, all: bool) -> Result<()> {
        let upto = if all { i64::MAX } else { now - KEPT * DAY };
        const NOTHING: &str = "title = '', place = '', link = '', memo = '', remind = '', style = ''";
        let t = self.db.transaction()?;
        t.execute(&format!("UPDATE entry SET {NOTHING}, deleted = CASE WHEN deleted = 2 OR NOT ?2 THEN deleted ELSE 3 END,
            changed = CASE WHEN deleted = 2 AND ?2 THEN max(changed + 1, ?3) ELSE changed END WHERE changed <= ?1 AND title || place || link || memo || remind || style <> '' AND deleted <> 0"), params![upto, all, now])?;
        t.execute("UPDATE todo SET title = '', style = '', deleted = CASE WHEN ?2 THEN 3 ELSE deleted END WHERE changed <= ?1 AND title || style <> '' AND deleted <> 0", params![upto, all])?;
        t.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_kept_longer_than_that() {
        let folder = std::env::temp_dir().join(format!("playvas-calendar-trash-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut s = Store::open(&folder.join("calendar.db")).unwrap();
        let d = Date::new(2026, 12, 1).unwrap();
        for t in ["가", "나"] { s.add(d, Line { title: t.into(), ..Line::default() }, None).unwrap(); }
        s.add_todo("다", None).unwrap();
        for e in s.range(d, d).unwrap() { s.remove(&e, Scope::This).unwrap(); }
        let t = s.todos(d).unwrap().remove(0);
        s.remove_todo(&t.id).unwrap();
        let (now, titles) = (s.now(), |s: &Store, at| s.trash_at(at).unwrap().into_iter().map(|t| (t.title, t.left)).collect::<Vec<_>>());
        assert_eq!(titles(&s, now + 1000).len(), 3);
        assert!(titles(&s, now + 1000).iter().all(|t| t.1 == 30));
        assert!(titles(&s, now + 29 * DAY + 1000).iter().all(|t| t.1 == 1));
        assert!(titles(&s, now + 30 * DAY + 1000).is_empty());
        s.clear_trash_at(now + 29 * DAY, false).unwrap();
        assert_eq!(titles(&s, now + 1000).len(), 3);
        s.clear_trash_at(now + 30 * DAY + 1000, false).unwrap();
        assert!(titles(&s, now + 1000).is_empty());
        let left: i32 = s.db.query_row("SELECT (SELECT count(*) FROM entry WHERE title <> '') + (SELECT count(*) FROM todo WHERE title <> '')", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0, "no text is left");
        drop(s);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
