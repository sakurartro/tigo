use crate::database::Database;
use crate::file_checker::find_matches;
use crate::types::Failed;
use anyhow::Result;
use std::thread;
use std::time::Duration;

pub fn run(db: &mut Database) -> Result<()> {
    loop {
        let expired = db.get_expired()?;
        if !expired.is_empty() {
            for item in expired {
                let parent = item
                    .path
                    .parent()
                    .ok_or_else(|| anyhow::anyhow!("path has no parent"))?;
                let query = item
                    .path
                    .to_str()
                    .ok_or_else(|| anyhow::anyhow!("path is not valid UTF-8"))?;
                let matches = find_matches(parent, query)?;
                if !(matches.is_empty()) {
                    let failed_item = Failed {
                        item: item.clone(),
                        num_matches: matches.len() as i64,
                        matches,
                    };
                    let _ = db.insert_blocked_items_into_db(&[failed_item]);
                    let _ = db.remove_item(&item.path);
                }
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
}
