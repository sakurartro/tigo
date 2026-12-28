use crate::types::{Failed, Item, Match};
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

    pub fn init_db(&self) -> Result<()> {
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS items_to_expire (
                item_path TEXT NOT NULL PRIMARY KEY,
                exp_date TEXT NOT NULL,
                items_inside TEXT NULL
            );",
            [],
        )?;

        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS blocked_items (
                item_path TEXT NOT NULL PRIMARY KEY,
                exp_date TEXT NOT NULL,
                items_inside TEXT NULL,
                num_matches INTEGER NOT NULL,
                matches TEXT NOT NULL
            );",
            [],
        )?;

        Ok(())
    }

    pub fn list_scheduled_items(&self) -> Result<Vec<Item>> {
        let mut stmt = self
            .conn
            .prepare("SELECT item_path, exp_date, items_inside FROM items_to_expire;")?;
        let rows = stmt.query_map([], |row| {
            Ok(Item {
                path: PathBuf::from(row.get::<_, String>(0)?),
                exp_date: row.get(1)?,
                items_inside: read_items_inside(row)?,
            })
        })?;

        rows.collect()
    }

    pub fn get_item(&self, path: &Path) -> Result<Item> {
        let mut stmt = self.conn.prepare(
            "SELECT item_path, exp_date, items_inside FROM items_to_expire WHERE item_path = ?",
        )?;
        stmt.query_row([path_as_text(path)?], |x| {
            Ok(Item {
                path: PathBuf::from(x.get::<_, String>(0)?),
                exp_date: x.get(1)?,
                items_inside: read_items_inside(x)?,
            })
        })
    }
    pub fn list_blocked_items(&self) -> Result<Vec<Failed>> {
        let mut stmt = self.conn.prepare(
            "SELECT item_path, exp_date, items_inside, num_matches, matches FROM blocked_items",
        )?;
        let rows = stmt.query_map([], |row| {
            let matches: String = row.get(4)?;

            Ok(Failed {
                item: Item {
                    path: PathBuf::from(row.get::<_, String>(0)?),
                    exp_date: row.get(1)?,
                    items_inside: read_items_inside(row)?,
                },
                num_matches: row.get(3)?,
                matches: serde_json::from_str::<Vec<Match>>(&matches).map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        4,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })?,
            })
        })?;

        rows.collect()
    }

    pub fn remove_item(&self, path: &Path) -> Result<()> {
        self.conn.execute(
            "DELETE FROM items_to_expire WHERE item_path = ?",
            params![path_as_text(path)?],
        )?;

        Ok(())
    }

    pub fn remove_blocked_item(&self, path: &Path) -> Result<()> {
        self.conn.execute(
            "DELETE FROM blocked_items WHERE item_path = ?",
            params![path_as_text(path)?],
        )?;

        Ok(())
    }

    pub fn insert_items_into_db(&mut self, data: &[Item]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO items_to_expire (item_path, exp_date, items_inside)
                VALUES (?, ?, ?) 
                ON CONFLICT (item_path) DO UPDATE SET
                    exp_date = excluded.exp_date,
                    items_inside = excluded.items_inside",
            )?;

            for item in data {
                stmt.execute(params![
                    path_as_text(&item.path)?,
                    item.exp_date,
                    item.items_inside
                        .as_ref()
                        .map(serde_json::to_string)
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?
                ])?;
            }
        }

        tx.commit()
    }

    pub fn insert_blocked_items_into_db(&mut self, data: &[Failed]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO blocked_items (item_path, exp_date, items_inside, num_matches, matches)
                VALUES (?, ?, ?, ?, ?) 
                ON CONFLICT (item_path) DO UPDATE SET
                    exp_date = excluded.exp_date,
                    items_inside = excluded.items_inside,
                    num_matches = excluded.num_matches,
                    matches = excluded.matches",
            )?;

            for item in data {
                stmt.execute(params![
                    path_as_text(&item.item.path)?,
                    item.item.exp_date,
                    item.item
                        .items_inside
                        .as_ref()
                        .map(serde_json::to_string)
                        .transpose()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?,
                    item.num_matches,
                    serde_json::to_string(&item.matches)
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?
                ])?;
            }
        }

        tx.commit()
    }
}

pub fn block_item(
    db: &mut Database,
    path: &Path,
    num_matches: i64,
    matches: Vec<Match>,
) -> Result<()> {
    let failed = Failed {
        item: db.get_item(path)?,
        num_matches: num_matches,
        matches: matches,
    };
    db.insert_blocked_items_into_db(&vec![failed])?;
    db.remove_item(path)?;
    Ok(())
}

fn read_items_inside(row: &rusqlite::Row<'_>) -> Result<Option<Vec<PathBuf>>> {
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
    fn test_init_db() {
        let db = Database::new(Path::new(":memory:")).unwrap();
        assert!(db.init_db().is_ok());
    }

    #[test]
    fn test_read_write() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();

        let path = PathBuf::from("test.txt");
        let exp_date = chrono::Utc::now();
        let items_inside = None;

        let item = Item {
            path: path.clone(),
            exp_date: exp_date.clone(),
            items_inside: items_inside.clone(),
        };

        db.insert_items_into_db(&[item]).unwrap();

        let items_db = db.list_scheduled_items().unwrap();

        assert_eq!(items_db.len(), 1);
        assert_eq!(items_db[0].path, path);
        assert_eq!(items_db[0].exp_date, exp_date);
        assert_eq!(items_db[0].items_inside, items_inside);
    }

    #[test]
    fn test_blocked_read_write() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let path = PathBuf::from("test.txt");
        let exp_date = chrono::Utc::now();
        let items_inside = None;

        let item = Item {
            path: path.clone(),
            exp_date: exp_date.clone(),
            items_inside: items_inside.clone(),
        };

        let matched = Match {
            path: path.clone(),
            line_num: 5,
            text: String::from("lol xd"),
        };

        let failed = Failed {
            item: item.clone(),
            num_matches: 1,
            matches: vec![matched.clone()],
        };

        db.insert_blocked_items_into_db(&[failed.clone()]).unwrap();

        let items = db.list_blocked_items().unwrap();

        assert_eq!(items.len(), 1);
        assert_eq!(items[0], failed);
    }

    #[test]
    fn test_deletion() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let item = Item {
            path: PathBuf::from("test.txt"),
            exp_date: chrono::Utc::now(),
            items_inside: None,
        };

        db.insert_items_into_db(&[item]).unwrap();
        assert_eq!(db.list_scheduled_items().unwrap().len(), 1);
        db.remove_item(Path::new("test.txt")).unwrap();

        let items_db = db.list_scheduled_items().unwrap();

        assert_eq!(items_db.len(), 0);
    }

    #[test]
    fn test_blocked_deletion() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();

        let path = PathBuf::from("test.txt");
        let exp_date = chrono::Utc::now();
        let items_inside = None;

        let item = Item {
            path: path.clone(),
            exp_date: exp_date.clone(),
            items_inside: items_inside.clone(),
        };

        let matched = Match {
            path: path.clone(),
            line_num: 5,
            text: String::from("lol xd"),
        };

        let failed = Failed {
            item: item.clone(),
            num_matches: 1,
            matches: vec![matched.clone()],
        };

        db.insert_blocked_items_into_db(&[failed.clone()]).unwrap();

        let items = db.list_blocked_items().unwrap();

        assert_eq!(1, items.len());

        db.remove_blocked_item(Path::new("test.txt")).unwrap();
        assert_eq!(0, db.list_blocked_items().unwrap().len());
    }

    #[test]
    fn test_json_ser_des() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let paths = vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")];

        let item = Item {
            path: PathBuf::from("folder"),
            exp_date: chrono::Utc::now(),
            items_inside: Some(paths.clone()),
        };

        db.insert_items_into_db(&[item]).unwrap();

        let items = db.list_scheduled_items().unwrap();

        assert_eq!(items[0].items_inside, Some(paths));
    }

    #[test]
    fn test_blocked_json_ser_des() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let paths = vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")];
        let item = Item {
            path: PathBuf::from("folder"),
            exp_date: chrono::Utc::now(),
            items_inside: Some(paths.clone()),
        };

        let matched = Match {
            path: PathBuf::from("folder"),
            line_num: 1,
            text: String::from("lol xd"),
        };

        let failed = Failed {
            item: item,
            num_matches: 1,
            matches: vec![matched.clone()],
        };

        db.insert_blocked_items_into_db(&[failed]).unwrap();

        let items = db.list_blocked_items().unwrap();

        assert_eq!(items[0].item.items_inside, Some(paths));
        assert_eq!(items[0].matches[0], matched);
    }

    #[test]
    fn test_update() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let past = chrono::Utc::now();
        let item = Item {
            path: PathBuf::from("test.txt"),
            exp_date: past,
            items_inside: None,
        };

        db.insert_items_into_db(&[item]).unwrap();

        let items = db.list_scheduled_items().unwrap();

        assert_eq!(items[0].exp_date, past);

        let future = chrono::Utc::now();

        let item = Item {
            path: PathBuf::from("test.txt"),
            exp_date: future,
            items_inside: None,
        };

        db.insert_items_into_db(&[item]).unwrap();
        let items = db.list_scheduled_items().unwrap();

        assert_eq!(items[0].exp_date, future);
    }

    #[test]
    fn test_blocked_update() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let paths = vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")];
        let past = chrono::Utc::now();
        let item = Item {
            path: PathBuf::from("folder"),
            exp_date: past.clone(),
            items_inside: Some(paths.clone()),
        };

        let matched = Match {
            path: PathBuf::from("folder"),
            line_num: 1,
            text: String::from("lol xd"),
        };

        let failed = Failed {
            item: item,
            num_matches: 1,
            matches: vec![matched],
        };

        db.insert_blocked_items_into_db(&[failed]).unwrap();

        let items = db.list_blocked_items().unwrap();

        assert_eq!(items[0].item.exp_date, past);

        let future = chrono::Utc::now();

        let item = Item {
            path: PathBuf::from("folder"),
            exp_date: future.clone(),
            items_inside: Some(paths.clone()),
        };

        let matched = Match {
            path: PathBuf::from("folder"),
            line_num: 1,
            text: String::from("lol xd"),
        };

        let failed = Failed {
            item: item,
            num_matches: 1,
            matches: vec![matched],
        };

        db.insert_blocked_items_into_db(&[failed]).unwrap();

        let items = db.list_blocked_items().unwrap();

        assert_eq!(items[0].item.exp_date, future);
    }

    #[test]
    fn test_tr_insertion() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let items = vec![
            Item {
                path: PathBuf::from("test1.txt"),
                exp_date: chrono::Utc::now(),
                items_inside: None,
            },
            Item {
                path: PathBuf::from("test2.txt"),
                exp_date: chrono::Utc::now(),
                items_inside: None,
            },
        ];

        db.insert_items_into_db(&items).unwrap();

        let items_db = db.list_scheduled_items().unwrap();

        assert_eq!(items_db.len(), items.len());
        assert_eq!(items, items_db);
    }

    #[test]
    fn test_blocked_tr_insertion() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let failed = vec![
            Failed {
                item: Item {
                    path: PathBuf::from("a.txt"),
                    exp_date: chrono::Utc::now(),
                    items_inside: None,
                },
                num_matches: 1,
                matches: vec![Match {
                    path: PathBuf::from("lol.txt"),
                    line_num: 12,
                    text: String::from("lol xd"),
                }],
            },
            Failed {
                item: Item {
                    path: PathBuf::from("b.txt"),
                    exp_date: chrono::Utc::now(),
                    items_inside: None,
                },
                num_matches: 1,
                matches: vec![Match {
                    path: PathBuf::from("looool.txt"),
                    line_num: 142,
                    text: String::from("lol xd"),
                }],
            },
        ];

        db.insert_blocked_items_into_db(&failed).unwrap();

        let items_db = db.list_blocked_items().unwrap();

        assert_eq!(items_db.len(), failed.len());
        assert_eq!(failed, items_db);
    }

    #[test]
    fn test_blocking() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let item = Item {
            path: PathBuf::from("test.txt"),
            exp_date: chrono::Utc::now(),
            items_inside: None,
        };
        db.insert_items_into_db(&[item]).unwrap();
        block_item(
            &mut db,
            &Path::new("test.txt"),
            1,
            vec![Match {
                path: PathBuf::from("test2.txt"),
                line_num: 100,
                text: String::from("LOL"),
            }],
        )
        .unwrap();

        let blocked_items: Vec<Failed> = db.list_blocked_items().unwrap();
        let items: Vec<Item> = db.list_scheduled_items().unwrap();

        assert_eq!(items.len(), 0);
        assert_eq!(blocked_items.len(), 1);
        assert_eq!(blocked_items[0].num_matches, 1);
        assert_eq!(blocked_items[0].matches[0].line_num, 100);
        assert_eq!(blocked_items[0].matches[0].path, PathBuf::from("test2.txt"));
        assert_eq!(blocked_items[0].matches[0].text, String::from("LOL"));
    }
}
