use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::Store;
use crate::{Result, model::ItemId};

/// A match in the title counts this many times more than one in the text.
const TITLE_WEIGHT: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    Task,
    Event,
    Mail,
}

impl SearchKind {
    fn name(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Event => "event",
            Self::Mail => "mail",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    pub item: ItemId,
    pub title: String,
}

impl Store {
    /// Finds items of one kind that contain every word of `text`, best match
    /// first. Words match from their start, and accents don't matter, so
    /// `mar` finds "Márk".
    pub fn search(&self, kind: SearchKind, text: &str, limit: u32) -> Result<Vec<SearchHit>> {
        // Quoting makes every word plain text, whatever FTS5 syntax it holds.
        let words: Vec<_> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| format!("\"{word}\"*"))
            .collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let mut query = self.conn.prepare_cached(
            "SELECT item_id, title
             FROM search_text JOIN search_items ON number = search_text.rowid
             WHERE search_text MATCH ?1 AND kind = ?2
             ORDER BY bm25(search_text, ?3, 1.0), number DESC
             LIMIT ?4",
        )?;
        let rows = query.query_map(
            params![words.join(" "), kind.name(), TITLE_WEIGHT, limit],
            |row| {
                Ok(SearchHit {
                    item: match kind {
                        SearchKind::Task => ItemId::Task(row.get(0)?),
                        SearchKind::Event => ItemId::Event(row.get(0)?),
                        SearchKind::Mail => ItemId::Mail(row.get(0)?),
                    },
                    title: row.get(1)?,
                })
            },
        )?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

/// Makes an item findable, replacing what was indexed for it before.
pub(super) fn index(conn: &Connection, item: ItemId, title: &str, body: &str) -> Result<()> {
    let (kind, id) = match item {
        ItemId::Task(id) => (SearchKind::Task, id.to_string()),
        ItemId::Event(id) => (SearchKind::Event, id.to_string()),
        ItemId::Mail(id) => (SearchKind::Mail, id.to_string()),
    };
    conn.execute(
        "INSERT INTO search_items (kind, item_id) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
        [kind.name(), &id],
    )?;
    let number: i64 = conn.query_row(
        "SELECT number FROM search_items WHERE item_id = ?1",
        [&id],
        |row| row.get(0),
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO search_text (rowid, title, body) VALUES (?1, ?2, ?3)",
        params![number, title, body],
    )?;
    Ok(())
}
