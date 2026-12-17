//! SQLite implementation of the tag port. Every tag SQL statement lives here;
//! the service only sees domain values and the port error.
//!
//! Row shapes, ordering and error wording are kept verbatim from the pre-port service.

use std::sync::{Arc, Mutex};

use harmony_domain::{Tag, TagCategory};
use harmony_ports::{PortError, Result, TagRepository};
use rusqlite::Connection;

use crate::services::tag::IntoTagsRepository;

/// Adapts the app's shared SQLite connection to the tag port.
pub struct SqliteTagRepository {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteTagRepository {
    pub fn new(conn: Arc<Mutex<Connection>>) -> Self {
        Self { conn }
    }
}

fn dbe(error: rusqlite::Error) -> PortError {
    PortError::Database(error.to_string())
}

fn db<T>(result: rusqlite::Result<T>) -> Result<T> {
    result.map_err(dbe)
}

fn map_category(row: &rusqlite::Row<'_>) -> rusqlite::Result<TagCategory> {
    Ok(TagCategory {
        id: row.get(0)?,
        name: row.get(1)?,
        color: row.get(2)?,
        sort_order: row.get(3)?,
        tags: Vec::new(),
    })
}

fn map_tag(row: &rusqlite::Row<'_>) -> rusqlite::Result<Tag> {
    Ok(Tag {
        id: row.get(0)?,
        category_id: row.get(1)?,
        name: row.get(2)?,
        color: row.get(3)?,
        sort_order: row.get(4)?,
    })
}

impl IntoTagsRepository for Arc<Mutex<Connection>> {
    fn into_tags_repository(self) -> Arc<dyn TagRepository> {
        Arc::new(SqliteTagRepository::new(self))
    }
}

impl TagRepository for SqliteTagRepository {
    fn get_categories(&self) -> Result<Vec<TagCategory>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let mut stmt = db(conn.prepare(
            "SELECT id, name, color, sort_order FROM tag_categories ORDER BY sort_order, name",
        ))?;
        let categories: Vec<TagCategory> = db(
            db(stmt.query_map([], map_category))?.collect::<std::result::Result<Vec<_>, _>>(),
        )?;

        let mut stmt = db(conn.prepare(
            "SELECT id, category_id, name, color, sort_order FROM tags ORDER BY sort_order, name",
        ))?;
        let tags: Vec<Tag> = db(
            db(stmt.query_map([], map_tag))?.collect::<std::result::Result<Vec<_>, _>>(),
        )?;

        let mut result = categories;
        for tag in tags {
            if let Some(cat) = result.iter_mut().find(|c| c.id == tag.category_id) {
                cat.tags.push(tag);
            }
        }
        Ok(result)
    }

    fn create_category(&self, name: &str, color: Option<&str>) -> Result<TagCategory> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let count: i32 = db(conn.query_row("SELECT COUNT(*) FROM tag_categories", [], |row| {
            row.get(0)
        }))?;
        if count >= 4 {
            return Err(PortError::InvalidOperation(
                "Maximum of 4 tag categories allowed".to_string(),
            ));
        }

        let max_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) FROM tag_categories",
                [],
                |row| row.get(0),
            )
            .unwrap_or(-1);

        let category = TagCategory {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            color: color.map(str::to_string).or_else(|| Some("#6366f1".to_string())),
            sort_order: max_order + 1,
            tags: Vec::new(),
        };

        db(conn.execute(
            "INSERT INTO tag_categories (id, name, color, sort_order) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                category.id,
                category.name,
                category.color,
                category.sort_order
            ],
        ))?;
        Ok(category)
    }

    fn update_category(
        &self,
        id: &str,
        name: Option<&str>,
        color: Option<&str>,
    ) -> Result<TagCategory> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        if let Some(n) = name {
            db(conn.execute(
                "UPDATE tag_categories SET name = ?1 WHERE id = ?2",
                rusqlite::params![n, id],
            ))?;
        }
        if let Some(c) = color {
            db(conn.execute(
                "UPDATE tag_categories SET color = ?1 WHERE id = ?2",
                rusqlite::params![c, id],
            ))?;
        }
        drop(conn);
        self.category(id)
    }

    fn delete_category(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute("DELETE FROM tag_categories WHERE id = ?1", [id]))?;
        Ok(())
    }

    fn create_tag(&self, category_id: &str, name: &str, color: Option<&str>) -> Result<Tag> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let max_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) FROM tags WHERE category_id = ?1",
                [&category_id],
                |row| row.get(0),
            )
            .unwrap_or(-1);

        let tag = Tag {
            id: uuid::Uuid::new_v4().to_string(),
            category_id: category_id.to_string(),
            name: name.to_string(),
            color: color.map(str::to_string),
            sort_order: max_order + 1,
        };

        db(conn.execute(
            "INSERT INTO tags (id, category_id, name, color, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![tag.id, tag.category_id, tag.name, tag.color, tag.sort_order],
        ))?;
        Ok(tag)
    }

    fn update_tag(&self, id: &str, name: Option<&str>, color: Option<&str>) -> Result<Tag> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        if let Some(n) = name {
            db(conn.execute(
                "UPDATE tags SET name = ?1 WHERE id = ?2",
                rusqlite::params![n, id],
            ))?;
        }
        if let Some(c) = color {
            db(conn.execute(
                "UPDATE tags SET color = ?1 WHERE id = ?2",
                rusqlite::params![c, id],
            ))?;
        }

        db(conn.query_row(
            "SELECT id, category_id, name, color, sort_order FROM tags WHERE id = ?1",
            [id],
            map_tag,
        ))
    }

    fn move_tag(&self, tag_id: &str, target_category_id: &str) -> Result<Tag> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;

        let (current_category_id, tag_name): (String, String) = db(conn.query_row(
            "SELECT category_id, name FROM tags WHERE id = ?1",
            [tag_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ))?;

        if current_category_id == target_category_id {
            return db(conn.query_row(
                "SELECT id, category_id, name, color, sort_order FROM tags WHERE id = ?1",
                [tag_id],
                map_tag,
            ));
        }

        let collision: bool = db(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM tags WHERE category_id = ?1 AND name = ?2)",
            rusqlite::params![target_category_id, tag_name],
            |row| row.get(0),
        ))?;
        if collision {
            return Err(PortError::InvalidOperation(
                "A tag with this name already exists in the target category".to_string(),
            ));
        }

        let max_order: i32 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) FROM tags WHERE category_id = ?1",
                [target_category_id],
                |row| row.get(0),
            )
            .unwrap_or(-1);

        db(conn.execute(
            "UPDATE tags SET category_id = ?1, sort_order = ?2 WHERE id = ?3",
            rusqlite::params![target_category_id, max_order + 1, tag_id],
        ))?;

        db(conn.query_row(
            "SELECT id, category_id, name, color, sort_order FROM tags WHERE id = ?1",
            [tag_id],
            map_tag,
        ))
    }

    fn delete_tag(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        db(conn.execute("DELETE FROM tags WHERE id = ?1", [id]))?;
        Ok(())
    }

    fn assign_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for track_id in track_ids {
            for tag_id in tag_ids {
                db(conn.execute(
                    "INSERT OR IGNORE INTO track_tags (track_id, tag_id) VALUES (?1, ?2)",
                    rusqlite::params![track_id, tag_id],
                ))?;
            }
        }
        Ok(())
    }

    fn remove_tags(&self, track_ids: &[String], tag_ids: &[String]) -> Result<()> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        for track_id in track_ids {
            for tag_id in tag_ids {
                db(conn.execute(
                    "DELETE FROM track_tags WHERE track_id = ?1 AND tag_id = ?2",
                    rusqlite::params![track_id, tag_id],
                ))?;
            }
        }
        Ok(())
    }

    fn get_tracks_by_tag(&self, tag_id: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut stmt = db(conn.prepare("SELECT track_id FROM track_tags WHERE tag_id = ?1"))?;
        let ids = db(stmt.query_map([tag_id], |row| row.get(0)))?
            .collect::<std::result::Result<Vec<String>, _>>();
        db(ids)
    }
}

impl SqliteTagRepository {
    /// Category by id with its tags, in the same shape `update_category` returns.
    fn category(&self, id: &str) -> Result<TagCategory> {
        let conn = self.conn.lock().map_err(|_| PortError::LockPoisoned)?;
        let mut category = db(conn.query_row(
            "SELECT id, name, color, sort_order FROM tag_categories WHERE id = ?1",
            [id],
            map_category,
        ))?;

        let mut stmt = db(conn.prepare(
            "SELECT id, category_id, name, color, sort_order FROM tags WHERE category_id = ?1 ORDER BY sort_order, name",
        ))?;
        category.tags = db(
            db(stmt.query_map([id], map_tag))?.collect::<std::result::Result<Vec<_>, _>>(),
        )?;
        Ok(category)
    }
}
