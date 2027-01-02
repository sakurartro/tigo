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

fn read_context_lines(
    path: &Path,
    line_number: i64,
    context_radius: Option<i64>,
) -> Result<Vec<String>> {
    let context_radius = context_radius.unwrap_or(5);
    let reader = BufReader::new(File::open(path)?);
    let skipped_lines = (line_number - 1 - context_radius).max(0);
    let mut lines = reader
        .lines()
        .skip(skipped_lines as usize)
        .take((context_radius * 2 + 1).max(0) as usize)
        .collect::<std::io::Result<Vec<String>>>()?;
    let highlight_index = (line_number - 1 - skipped_lines) as usize;
    if highlight_index < lines.len() {
        lines[highlight_index] = format!("\x1b[31m{}\x1b[0m", lines[highlight_index]);
    }

    Ok(lines
        .into_iter()
        .enumerate()
        .map(|(index, line)| format!("{}: {line}", skipped_lines as usize + index + 1))
        .collect())
}

fn format_summary(db: &mut Database) -> Result<String> {
    let summary = format!(
        "Scheduled: {}\n\x1b[31mBlocked: {}\x1b[0m",
        db.list_scheduled()?.len(),
        db.list_blocked()?.len()
    );
    Ok(summary)
}

fn format_full_report(db: &mut Database) -> Result<String> {
    let mut report = format_summary(db)?;
    let blocked_items = db.list_blocked()?;
    for blocked_item in blocked_items {
        if blocked_item.matches.is_empty() {
            report.push_str(&format!(
                "\n{}: unable to determine search root",
                blocked_item.item.path.display()
            ));
            continue;
        }
        report.push_str(&format!(
            "\n{}:{}",
            blocked_item.item.path.display(),
            blocked_item.matches.len()
        ));
        for reference in blocked_item.matches {
            report.push_str(&format!("\n  {}", reference.path.display()));
            for line in read_context_lines(&reference.path, reference.line_number, None)? {
                report.push_str("\n    ");
                report.push_str(&line);
            }
        }
    }

    Ok(report)
}

fn is_less_available() -> bool {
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
        println!("{}", format_summary(db)?);
        return Ok(());
    }

    let report = format_full_report(db)?;

    if !is_less_available() {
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
    use crate::types::{BlockedItem, ReferenceMatch, ScheduledItem};

    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::tempdir;

    #[test]
    fn reads_and_highlights_context_lines() -> Result<()> {
        let temp = tempdir()?;
        let root = temp.path();
        fs::write(
            root.join("item1"),
            "line1\nline2\nline3\nline4\nline5\nline6\nline7\nline8\nline9\nline10\n",
        )?;
        fs::write(root.join("item2"), "")?;

        let lines = read_context_lines(&root.join("item1"), 6, Some(2))?;
        assert_eq!(
            lines,
            vec![
                "4: line4",
                "5: line5",
                "6: \x1b[31mline6\x1b[0m",
                "7: line7",
                "8: line8"
            ]
        );
        let lines = read_context_lines(&root.join("item2"), 6, Some(8))?;
        assert_eq!(Vec::<String>::new(), lines);
        Ok(())
    }

    #[test]
    fn formats_indented_reference_context() -> Result<()> {
        let temp = tempdir()?;
        let path = temp.path().join("match.txt");
        fs::write(&path, "before\nmatch\nafter\n")?;
        let mut db = Database::new(Path::new(":memory:"))?;
        db.init()?;
        db.upsert_blocked(&[BlockedItem {
            item: ScheduledItem {
                path: PathBuf::from("blocked.txt"),
                expires_at: chrono::Utc::now(),
                children: None,
            },
            matches: vec![ReferenceMatch {
                path: path.clone(),
                line_number: 2,
                text: String::from("match"),
            }],
        }])?;

        assert_eq!(
            format_full_report(&mut db)?,
            format!(
                "Scheduled: 0\n\x1b[31mBlocked: 1\x1b[0m\nblocked.txt:1\n  {}\n    1: before\n    2: \x1b[31mmatch\x1b[0m\n    3: after",
                path.display()
            )
        );
        Ok(())
    }

    #[test]
    fn formats_scheduled_and_blocked_counts() -> Result<()> {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let item_blocked = BlockedItem {
            item: ScheduledItem {
                path: PathBuf::from("/home/sakurartro/codeforces/34B.cpp"),
                expires_at: chrono::Utc::now() - chrono::TimeDelta::days(10),
                children: None,
            },
            matches: vec![ReferenceMatch {
                path: PathBuf::from("~/Downloads/w2.txt"),
                line_number: 2,
                text: String::from("www"),
            }],
        };
        let item1 = ScheduledItem {
            path: PathBuf::from("/home/sakurartro/README"),
            expires_at: chrono::Utc::now() + chrono::TimeDelta::weeks(1),
            children: None,
        };
        let item2 = ScheduledItem {
            path: PathBuf::from("/etc/security/access.conf"),
            expires_at: chrono::Utc::now() + chrono::TimeDelta::weeks(50),
            children: None,
        };

        let _ = db.upsert_scheduled(&[item1, item2]);
        let _ = db.upsert_blocked(&[item_blocked]);
        let status = "Scheduled: 2\n\x1b[31mBlocked: 1\x1b[0m";

        assert_eq!(format_summary(&mut db)?, String::from(status));
        Ok(())
    }
}
