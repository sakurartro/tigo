use crate::config::load_config;
use crate::database::Database;
use crate::file_checker::{find_references, resolve_search_root};
use crate::types::BlockedItem;
use anyhow::Result;
use std::thread;
use std::time::Duration;

pub fn run(db: &mut Database) -> Result<()> {
    let cfg = load_config(None)?;
    loop {
        let expired_items = db.list_expired()?;
        if !expired_items.is_empty() {
            for item in expired_items {
                let search_root = resolve_search_root(&item.path, &cfg);
                if search_root.is_err() {
                    db.upsert_blocked(&[BlockedItem {
                        item: item.clone(),
                        matches: Vec::new(),
                    }])?;
                    db.remove_scheduled(&item.path)?;
                    continue;
                }
                let search_root = search_root?;

                let query = item
                    .path
                    .to_str()
                    .ok_or_else(|| anyhow::anyhow!("path is not valid UTF-8"))?;
                let matches = find_references(&search_root, query)?;
                if !(matches.is_empty()) {
                    let blocked_item = BlockedItem {
                        item: item.clone(),
                        matches,
                    };
                    db.upsert_blocked(&[blocked_item])?;
                    db.remove_scheduled(&item.path)?;
                }
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
}
