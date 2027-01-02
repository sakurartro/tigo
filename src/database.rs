use crate::types::{BlockedItem, ReferenceMatch, ScheduledItem};
use rusqlite::{Connection, Result, params};
use std::path::{Path, PathBuf};

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn new(path: &Path) -> Result<Self> {
        Ok(Self {
            conn: Connection::open(path)?,
        })
    }

    pub fn init(&self) -> Result<()> {
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS items_to_expire (
                item_path TEXT NOT NULL PRIMARY KEY,
                expires_at TEXT NOT NULL,
                children TEXT NULL
            );",
            [],
        )?;

        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS blocked_items (
                item_path TEXT NOT NULL PRIMARY KEY,
                expires_at TEXT NOT NULL,
                children TEXT NULL,
                matches TEXT NOT NULL
            );",
            [],
        )?;

        Ok(())
    }

    pub fn list_scheduled(&self) -> Result<Vec<ScheduledItem>> {
        let mut stmt = self
            .conn
            .prepare("SELECT item_path, expires_at, children FROM items_to_expire;")?;
        let rows = stmt.query_map([], |row| {
            Ok(ScheduledItem {
                path: PathBuf::from(row.get::<_, String>(0)?),
                expires_at: row.get(1)?,
                children: read_children(row)?,
            })
        })?;

        rows.collect()
    }

    pub fn list_expired(&self) -> Result<Vec<ScheduledItem>> {
        let now = chrono::Utc::now();
        let mut stmt = self.conn.prepare(
            "SELECT item_path, expires_at, children FROM items_to_expire WHERE expires_at <= ?",
        )?;
        let rows = stmt.query_map(params![now], |row| {
            Ok(ScheduledItem {
                path: PathBuf::from(row.get::<_, String>(0)?),
                expires_at: row.get(1)?,
                children: read_children(row)?,
            })
        })?;

        rows.collect()
    }

    pub fn list_blocked(&self) -> Result<Vec<BlockedItem>> {
        let mut stmt = self
            .conn
            .prepare("SELECT item_path, expires_at, children, matches FROM blocked_items")?;
        let rows = stmt.query_map([], |row| {
            let matches: String = row.get(3)?;

            Ok(BlockedItem {
                item: ScheduledItem {
                    path: PathBuf::from(row.get::<_, String>(0)?),
                    expires_at: row.get(1)?,
                    children: read_children(row)?,
                },
                matches: serde_json::from_str::<Vec<ReferenceMatch>>(&matches).map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?,
            })
        })?;

        rows.collect()
    }

    pub fn remove_scheduled(&self, path: &Path) -> Result<()> {
        self.conn.execute(
            "DELETE FROM items_to_expire WHERE item_path = ?",
            params![path_as_text(path)?],
        )?;

        Ok(())
    }
    #[allow(dead_code)]
    pub fn remove_blocked(&self, path: &Path) -> Result<()> {
        self.conn.execute(
            "DELETE FROM blocked_items WHERE item_path = ?",
            params![path_as_text(path)?],
        )?;

        Ok(())
    }

    pub fn upsert_scheduled(&mut self, items: &[ScheduledItem]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO items_to_expire (item_path, expires_at, children)
                VALUES (?, ?, ?)
                ON CONFLICT (item_path) DO UPDATE SET
                    expires_at = excluded.expires_at,
                    children = excluded.children",
            )?;

            for item in items {
                stmt.execute(params![
                    path_as_text(&item.path)?,
                    item.expires_at,
                    item.children
                        .as_ref()
                        .map(serde_json::to_string)
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?
                ])?;
            }
        }

        tx.commit()
    }

    pub fn upsert_blocked(&mut self, items: &[BlockedItem]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO blocked_items (item_path, expires_at, children, matches)
                VALUES (?, ?, ?, ?)
                ON CONFLICT (item_path) DO UPDATE SET
                    expires_at = excluded.expires_at,
                    children = excluded.children,
                    matches = excluded.matches",
            )?;

            for item in items {
                stmt.execute(params![
                    path_as_text(&item.item.path)?,
                    item.item.expires_at,
                    item.item
                        .children
                        .as_ref()
                        .map(serde_json::to_string)
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    serde_json::to_string(&item.matches)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?
                ])?;
            }
        }

        tx.commit()
    }
}

fn read_children(row: &rusqlite::Row<'_>) -> Result<Option<Vec<PathBuf>>> {
    row.get::<_, Option<String>>(2)?
        .map(|json| serde_json::from_str(&json))
        .transpose()
        .map_err(|err| {
            rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(err))
        })
}

fn path_as_text(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| {
        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("path is not valid UTF-8: {path:?}"),
        )))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_database() {
        let db = Database::new(Path::new(":memory:")).unwrap();
        assert!(db.init().is_ok());
    }

    #[test]
    fn stores_scheduled_item() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();

        let path = PathBuf::from("test.txt");
        let expires_at = chrono::Utc::now();
        let children = None;

        let item = ScheduledItem {
            path: path.clone(),
            expires_at,
            children: children.clone(),
        };

        db.upsert_scheduled(&[item]).unwrap();

        let stored_items = db.list_scheduled().unwrap();

        assert_eq!(stored_items.len(), 1);
        assert_eq!(stored_items[0].path, path);
        assert_eq!(stored_items[0].expires_at, expires_at);
        assert_eq!(stored_items[0].children, children);
    }

    #[test]
    fn stores_blocked_item() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let path = PathBuf::from("test.txt");
        let expires_at = chrono::Utc::now();
        let children = None;

        let item = ScheduledItem {
            path: path.clone(),
            expires_at,
            children: children.clone(),
        };

        let reference = ReferenceMatch {
            path: path.clone(),
            line_number: 5,
            text: String::from("lol xd"),
        };

        let failed = BlockedItem {
            item: item.clone(),
            matches: vec![reference.clone()],
        };

        db.upsert_blocked(std::slice::from_ref(&failed)).unwrap();

        let items = db.list_blocked().unwrap();

        assert_eq!(items.len(), 1);
        assert_eq!(items[0], failed);
    }

    #[test]
    fn removes_scheduled_item() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let item = ScheduledItem {
            path: PathBuf::from("test.txt"),
            expires_at: chrono::Utc::now(),
            children: None,
        };

        db.upsert_scheduled(&[item]).unwrap();
        assert_eq!(db.list_scheduled().unwrap().len(), 1);
        db.remove_scheduled(Path::new("test.txt")).unwrap();

        let stored_items = db.list_scheduled().unwrap();

        assert_eq!(stored_items.len(), 0);
    }

    #[test]
    fn removes_blocked_item() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();

        let path = PathBuf::from("test.txt");
        let expires_at = chrono::Utc::now();
        let children = None;

        let item = ScheduledItem {
            path: path.clone(),
            expires_at,
            children: children.clone(),
        };

        let reference = ReferenceMatch {
            path: path.clone(),
            line_number: 5,
            text: String::from("lol xd"),
        };

        let failed = BlockedItem {
            item: item.clone(),
            matches: vec![reference.clone()],
        };

        db.upsert_blocked(std::slice::from_ref(&failed)).unwrap();

        let items = db.list_blocked().unwrap();

        assert_eq!(1, items.len());

        db.remove_blocked(Path::new("test.txt")).unwrap();
        assert_eq!(0, db.list_blocked().unwrap().len());
    }

    #[test]
    fn preserves_scheduled_children() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let paths = vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")];

        let item = ScheduledItem {
            path: PathBuf::from("folder"),
            expires_at: chrono::Utc::now(),
            children: Some(paths.clone()),
        };

        db.upsert_scheduled(&[item]).unwrap();

        let items = db.list_scheduled().unwrap();

        assert_eq!(items[0].children, Some(paths));
    }

    #[test]
    fn preserves_blocked_children_and_matches() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let paths = vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")];
        let item = ScheduledItem {
            path: PathBuf::from("folder"),
            expires_at: chrono::Utc::now(),
            children: Some(paths.clone()),
        };

        let reference = ReferenceMatch {
            path: PathBuf::from("folder"),
            line_number: 1,
            text: String::from("lol xd"),
        };

        let failed = BlockedItem {
            item,
            matches: vec![reference.clone()],
        };

        db.upsert_blocked(&[failed]).unwrap();

        let items = db.list_blocked().unwrap();

        assert_eq!(items[0].item.children, Some(paths));
        assert_eq!(items[0].matches[0], reference);
    }

    #[test]
    fn updates_scheduled_item() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let original_date = chrono::Utc::now();
        let item = ScheduledItem {
            path: PathBuf::from("test.txt"),
            expires_at: original_date,
            children: None,
        };

        db.upsert_scheduled(&[item]).unwrap();

        let items = db.list_scheduled().unwrap();

        assert_eq!(items[0].expires_at, original_date);

        let updated_date = chrono::Utc::now();

        let item = ScheduledItem {
            path: PathBuf::from("test.txt"),
            expires_at: updated_date,
            children: None,
        };

        db.upsert_scheduled(&[item]).unwrap();
        let items = db.list_scheduled().unwrap();

        assert_eq!(items[0].expires_at, updated_date);
    }

    #[test]
    fn updates_blocked_item() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let paths = vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")];
        let original_date = chrono::Utc::now();
        let item = ScheduledItem {
            path: PathBuf::from("folder"),
            expires_at: original_date,
            children: Some(paths.clone()),
        };

        let reference = ReferenceMatch {
            path: PathBuf::from("folder"),
            line_number: 1,
            text: String::from("lol xd"),
        };

        let failed = BlockedItem {
            item,
            matches: vec![reference],
        };

        db.upsert_blocked(&[failed]).unwrap();

        let items = db.list_blocked().unwrap();

        assert_eq!(items[0].item.expires_at, original_date);

        let updated_date = chrono::Utc::now();

        let item = ScheduledItem {
            path: PathBuf::from("folder"),
            expires_at: updated_date,
            children: Some(paths.clone()),
        };

        let reference = ReferenceMatch {
            path: PathBuf::from("folder"),
            line_number: 1,
            text: String::from("lol xd"),
        };

        let failed = BlockedItem {
            item,
            matches: vec![reference],
        };

        db.upsert_blocked(&[failed]).unwrap();

        let items = db.list_blocked().unwrap();

        assert_eq!(items[0].item.expires_at, updated_date);
    }

    #[test]
    fn stores_multiple_scheduled_items() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let items = vec![
            ScheduledItem {
                path: PathBuf::from("test1.txt"),
                expires_at: chrono::Utc::now(),
                children: None,
            },
            ScheduledItem {
                path: PathBuf::from("test2.txt"),
                expires_at: chrono::Utc::now(),
                children: None,
            },
        ];

        db.upsert_scheduled(&items).unwrap();

        let stored_items = db.list_scheduled().unwrap();

        assert_eq!(stored_items.len(), items.len());
        assert_eq!(items, stored_items);
    }

    #[test]
    fn stores_multiple_blocked_items() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let failed = vec![
            BlockedItem {
                item: ScheduledItem {
                    path: PathBuf::from("a.txt"),
                    expires_at: chrono::Utc::now(),
                    children: None,
                },
                matches: vec![ReferenceMatch {
                    path: PathBuf::from("lol.txt"),
                    line_number: 12,
                    text: String::from("lol xd"),
                }],
            },
            BlockedItem {
                item: ScheduledItem {
                    path: PathBuf::from("b.txt"),
                    expires_at: chrono::Utc::now(),
                    children: None,
                },
                matches: vec![ReferenceMatch {
                    path: PathBuf::from("looool.txt"),
                    line_number: 142,
                    text: String::from("lol xd"),
                }],
            },
        ];

        db.upsert_blocked(&failed).unwrap();

        let stored_items = db.list_blocked().unwrap();

        assert_eq!(stored_items.len(), failed.len());
        assert_eq!(failed, stored_items);
    }

    #[test]
    fn returns_only_expired_items() {
        use chrono::{TimeDelta, Utc};

        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let now = Utc::now();
        let item = ScheduledItem {
            path: PathBuf::from("test.txt"),
            expires_at: now + TimeDelta::days(1),
            children: None,
        };
        let expired_item = ScheduledItem {
            path: PathBuf::from("exp.txt"),
            expires_at: now - TimeDelta::days(67),
            children: None,
        };
        db.upsert_scheduled(&[item, expired_item]).unwrap();
        let scheduled_items = db.list_scheduled().unwrap();
        let expired_items = db.list_expired().unwrap();
        assert_eq!(scheduled_items.len(), 2);
        assert_eq!(expired_items.len(), 1);
        assert_eq!(expired_items[0].path, Path::new("exp.txt"));
    }
}
