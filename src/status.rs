use crate::database::Database;
use anyhow::Result;
use clap::Args;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Args)]
pub(crate) struct StatusArgs {
    #[arg(short, long)]
    full: bool,
}

fn get_lines_nearby(path: &Path, line_num: i64, block_size: Option<i64>) -> Result<Vec<String>> {
    let block_size = block_size.unwrap_or(5);
    let reader = BufReader::new(File::open(path)?);
    let skipped = (line_num - 1 - block_size).max(0);
    let mut lines = reader
        .lines()
        .skip(skipped as usize)
        .take((block_size * 2 + 1).max(0) as usize)
        .collect::<std::io::Result<Vec<String>>>()?;
    let index = (line_num - 1 - skipped) as usize;
    if index < lines.len() {
        lines[index] = format!("\x1b[31m{}\x1b[0m", lines[index]);
    }

    Ok(lines)
}

fn status_short(db: &mut Database) -> Result<String> {
    let status_str = format!(
        "Scheduled: {}\n\x1b[31mBlocked: {}\x1b[0m",
        db.list_scheduled_items()?.len(),
        db.list_blocked_items()?.len()
    );
    Ok(status_str)
}

fn status_full(db: &mut Database) -> Result<String> {
    let mut status = status_short(db)?;
    let failed = db.list_blocked_items()?;
    for item in failed {
        status.push_str(&format!(
            "\n{}:{}",
            item.item.path.display(),
            item.num_matches
        ));
        for match_block in item.matches {
            let lines = get_lines_nearby(&item.item.path, match_block.line_num, None)?;
            status.push('\n');
            status.push_str(&lines.join("\n"));
        }
    }

    Ok(status)
}

fn check_less() -> bool {
    Command::new("less")
        .arg("--version")
        .stdout(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub(crate) fn run(args: StatusArgs, db: &mut Database) -> Result<()> {
    let StatusArgs { full } = args;
    if !full {
        println!("{}", status_short(db)?);
        return Ok(());
    }

    let report = status_full(db)?;

    if !check_less() {
        println!("{}", report);
        return Ok(());
    }

    let mut less = Command::new("less")
        .arg("-RFX")
        .stdin(Stdio::piped())
        .spawn()?;
    writeln!(less.stdin.take().unwrap(), "{report}")?;
    less.wait()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::types::{Failed, Item, Match};

    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::tempdir;

    #[test]
    fn test_lines_nearby() -> Result<()> {
        let temp = tempdir()?;
        let root = temp.path();
        fs::write(
            root.join("item1"),
            "line1\nline2\nline3\nline4\nline5\nline6\nline7\nline8\nline9\nline10\n",
        )?;
        fs::write(root.join("item2"), "")?;

        let lines = get_lines_nearby(&root.join("item1"), 6, Some(2))?;
        assert_eq!(
            lines,
            vec!["line4", "line5", "\x1b[31mline6\x1b[0m", "line7", "line8"]
        );
        let lines = get_lines_nearby(&root.join("item2"), 6, Some(8))?;
        assert_eq!(Vec::<String>::new(), lines);
        Ok(())
    }

    #[test]
    fn test_status_short() -> Result<()> {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        let item_blocked = Failed {
            item: Item {
                path: PathBuf::from("/home/sakurartro/codeforces/34B.cpp"),
                exp_date: chrono::Utc::now() - chrono::TimeDelta::days(10),
                items_inside: None,
            },
            num_matches: 1,
            matches: vec![Match {
                path: PathBuf::from("~/Downloads/w2.txt"),
                line_num: 2,
                text: String::from("www"),
            }],
        };
        let item1 = Item {
            path: PathBuf::from("/home/sakurartro/README"),
            exp_date: chrono::Utc::now() + chrono::TimeDelta::weeks(1),
            items_inside: None,
        };
        let item2 = Item {
            path: PathBuf::from("/etc/security/access.conf"),
            exp_date: chrono::Utc::now() + chrono::TimeDelta::weeks(50),
            items_inside: None,
        };

        let _ = db.insert_items_into_db(&[item1, item2]);
        let _ = db.insert_blocked_items_into_db(&[item_blocked]);
        let status = "Scheduled: 2\n\x1b[31mBlocked: 1\x1b[0m";

        assert_eq!(status_short(&mut db)?, String::from(status));
        Ok(())
    }
}
