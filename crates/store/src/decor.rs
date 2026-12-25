//! What the user puts on days: a colour and a sticker, for one day or for the same one of every month or year.
use crate::*;
use playvas_calendar_core::{date::days_in_month, style::{Decor, Every, Wash}};

/// A stored row. An empty one was taken away.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Day { pub every: Every, pub day: i32, pub decor: Decor }

/// The number a day is stored under.
fn number(every: Every, d: Date) -> i32 { match every { Every::Once => d.number(), Every::Month => d.day() as i32, Every::Year => (d.month() * 100 + d.day()) as i32 } }
/// The numbers a day is found under. The last day of a month also stands for those that the month does not have.
fn numbers(every: Every, d: Date) -> Vec<i32> {
    let (y, m, k) = d.ymd();
    let last = if k == days_in_month(y, m) { 31 } else { k };
    match every {
        Every::Once => vec![d.number()],
        Every::Month => (k..=last).map(|k| k as i32).collect(),
        Every::Year => (k..=if m == 2 { last.min(29) } else { k }).map(|k| (m * 100 + k) as i32).collect(),
    }
}

const COLUMNS: &str = "every, day, color, part, sticker";
fn read(r: &Found) -> Result<Day> {
    let part: u8 = r.get(3)?;
    Ok(Day { every: Every::from_number(r.get(0)?).unwrap_or_default(), day: r.get(1)?, decor: Decor { wash: r.get::<_, Option<u32>>(2)?.map(|color| Wash { color, part }), sticker: r.get(4)? } })
}
pub(crate) fn write(t: &Transaction, r: &Day, now: i64) -> Result<()> {
    let d = &r.decor;
    t.prepare_cached("INSERT INTO decor (every, day, color, part, sticker, deleted, changed) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        ON CONFLICT (every, day) DO UPDATE SET color = ?3, part = ?4, sticker = ?5, deleted = ?6, changed = ?7")?
        .execute(params![r.every as u8, r.day, d.wash.map(|w| w.color), d.wash.map_or(0, |w| w.part), d.sticker, d.is_empty(), now])?;
    Ok(())
}

impl Store {
    fn decor_row(&self, every: Every, day: i32) -> Result<Option<Day>> {
        self.db.prepare_cached(&format!("SELECT {COLUMNS} FROM decor WHERE every = ?1 AND day = ?2"))?.query_row(params![every as u8, day], read).optional()
    }
    /// What is on the days from `from` to `to`. One for that day alone comes first, then one of every year, then one of every month.
    pub fn decors(&self, from: Date, to: Date) -> Result<HashMap<Date, (Decor, Every)>> {
        let all: HashMap<(Every, i32), Decor> = self.db.prepare_cached(&format!("SELECT {COLUMNS} FROM decor WHERE deleted = 0 AND (every <> 0 OR day BETWEEN ?1 AND ?2)"))?
            .query_map([from.number(), to.number()], read)?.map(|r| r.map(|r| ((r.every, r.day), r.decor))).collect::<Result<_>>()?;
        if all.is_empty() { return Ok(HashMap::new()) }
        let of = |d: Date| [Every::Once, Every::Year, Every::Month].into_iter().find_map(|e| numbers(e, d).into_iter().find_map(|n| Some((all.get(&(e, n))?.clone(), e))));
        Ok((0..=to.days_since(from)).map(|n| from.add(n)).filter_map(|d| Some((d, of(d)?))).collect())
    }
    pub fn decor(&self, d: Date) -> Result<(Decor, Every)> { Ok(self.decors(d, d)?.remove(&d).unwrap_or_default()) }
    /// Puts something on a day, or takes it away when it is empty. `from` = the kind it was changed from, which is taken away when it becomes another one.
    /// Without it nothing else changes, so that one for the day alone can lie above that of every month.
    pub fn set_decor(&mut self, d: Date, decor: &Decor, every: Every, from: Option<Every>) -> Result<bool> {
        // The rows may be those of a day this month does not have
        let there = |every: Every| -> Result<Option<Day>> {
            for n in numbers(every, d) { if let Some(r) = self.decor_row(every, n)?.filter(|r| !r.decor.is_empty()) { return Ok(Some(r)) } }
            Ok(None)
        };
        let old = match from { Some(f) if f != every => there(f)?, _ => None };
        let to = there(every)?.map_or(number(every, d), |r| r.day);
        let before = self.decor_row(every, to)?;
        self.act((d, d), |w| {
            if let Some(r) = old { w.decor.push((Some(r.clone()), Day { decor: Decor::default(), ..r })) }
            w.decor.push((before, Day { every, day: to, decor: decor.clone() }));
            Ok(())
        })
    }
}
