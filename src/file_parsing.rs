use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};
pub fn get_root_items(path: &Path) -> Result<Vec<PathBuf>> {
    let mut items = Vec::new();
    for entry in fs::read_dir(path)? {
        let path = std::path::absolute(entry?.path())?;
        items.push(path);
    }
    Ok(items)
}
