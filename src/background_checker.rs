use crate::config::load_config;
use crate::database::Database;
use crate::file_checker::{find_matches, get_root};
use crate::types::Failed;
use anyhow::Result;
use std::thread;
use std::time::Duration;

pub fn run(db: &mut Database) -> Result<()> {
    let cfg = load_config(None)?;
    loop {
        let expired = db.get_expired()?;
        if !expired.is_empty() {
            for item in expired {
                let root = get_root(&item.path, &cfg);
                if root.is_err() {
                    let _ = db.insert_blocked_items_into_db(&[Failed {
                        item: item.clone(),
                        num_matches: 0,
                        matches: Vec::new(),
                    }])?;
                    let _ = db.remove_item(&item.path)?;
                    continue;
                }
                let root = root?;

                let query = item
                    .path
                    .to_str()
                    .ok_or_else(|| anyhow::anyhow!("path is not valid UTF-8"))?;
                let matches = find_matches(&root, query)?;
                if !(matches.is_empty()) {
                    let failed_item = Failed {
                        item: item.clone(),
                        num_matches: matches.len() as i64,
                        matches,
                    };
                    let _ = db.insert_blocked_items_into_db(&[failed_item])?;
                    let _ = db.remove_item(&item.path)?;
                }
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
}
