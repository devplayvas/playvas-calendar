//! Themes that the user made. Their pictures are files next to this one.
use crate::*;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Made { pub id: String, pub name: String, pub value: String }

impl Store {
    /// A new name for something that is stored.
    pub fn fresh_id(&self) -> Result<String> { self.new_id() }
    /// In the order they were made.
    pub fn themes(&self) -> Result<Vec<Made>> {
        self.db.prepare_cached("SELECT id, name, value FROM theme WHERE deleted = 0 ORDER BY rowid")?.query_map([], |r| Ok(Made { id: r.get(0)?, name: r.get(1)?, value: r.get(2)? }))?.collect()
    }
    /// Adds one, or changes the one with this id.
    pub fn keep_theme(&self, t: &Made) -> Result<()> {
        self.db.prepare_cached("INSERT INTO theme (id, name, value, deleted, changed) VALUES (?1, ?2, ?3, 0, ?4) ON CONFLICT (id) DO UPDATE SET name = ?2, value = ?3, deleted = 0, changed = ?4")?.execute(params![t.id, t.name, t.value, self.now()])?;
        Ok(())
    }
    /// Its row stays, so that another computer learns that it is gone.
    pub fn drop_theme(&self, id: &str) -> Result<()> {
        self.db.prepare_cached("UPDATE theme SET name = '', value = '', deleted = 1, changed = ?2 WHERE id = ?1")?.execute(params![id, self.now()])?;
        Ok(())
    }
}
