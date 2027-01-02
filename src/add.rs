use crate::filesystem::list_children;
use crate::{database::Database, types::ScheduledItem};
use anyhow::Result;
use chrono::{DateTime, NaiveDateTime, Utc};
use clap::Args;
use cliclack::{input, multiselect};
use std::env;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub(crate) struct AddArgs {
    target: String,
    #[arg(long, short)]
    date: Option<String>,
}

fn parse_expires_at(input: &str) -> Result<DateTime<Utc>> {
    let naive_expires_at = NaiveDateTime::parse_from_str(input, "%Y-%m-%d %H:%M")?;
    Ok(naive_expires_at.and_utc())
}

fn prompt_expiration_date() -> Result<DateTime<Utc>> {
    let date_input: String = input("Type a date in Y-M-D H:M format, ex: 2026-12-12 12:12")
        .validate(|value: &String| {
            if value.is_empty() {
                Err("Date is required!")
            } else if parse_expires_at(value).is_err() {
                Err("Wrong format! Type a date in Y-M-D H:M format, ex: 2026-12-12 12:12")
            } else {
                Ok(())
            }
        })
        .interact()?;
    parse_expires_at(&date_input)
}

fn add_interactively(db: &mut Database, cwd: &Path) -> Result<()> {
    let options: Vec<(PathBuf, String, &str)> = list_children(cwd)?
        .into_iter()
        .map(|path| {
            let label = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            (path, label, "")
        })
        .collect();
    if options.is_empty() {
        let _ = cliclack::outro_cancel("There are no elements in current working directory");
        return Ok(());
    }
    let selected: Vec<PathBuf> = multiselect("Choose items").items(&options).interact()?;

    let expires_at: DateTime<Utc> = prompt_expiration_date()?;

    let items: Result<Vec<ScheduledItem>> = selected
        .into_iter()
        .map(|path| {
            let children = if path.is_dir() {
                Some(list_children(&path)?)
            } else {
                None
            };

            Ok(ScheduledItem {
                path: std::path::absolute(&path)?,
                expires_at,
                children,
            })
        })
        .collect();

    let items = items?;

    db.upsert_scheduled(&items)?;

    for item in items {
        let children_display = match item.children {
            None => "None".to_string(),
            Some(list) => format!("{:?}", list), // или list.join(", "), если внутри String
        };

        println!(
            "Added:\npath: {}\nexp_date: {}\nitems_inside: {}",
            item.path.display(),
            item.expires_at,
            children_display
        );
    }

    Ok(())
}

pub(crate) fn run(args: AddArgs, db: &mut Database) -> Result<()> {
    let AddArgs { target, date } = args;
    if target == "." {
        let cwd = env::current_dir()?;
        add_interactively(db, &cwd)?;
        return Ok(());
    }

    let expires_at = if let Some(date_input) = &date {
        parse_expires_at(date_input)?
    } else {
        prompt_expiration_date()?
    };

    let item = ScheduledItem {
        path: std::path::absolute(&target)?,
        expires_at,
        children: if PathBuf::from(target.clone()).is_dir() {
            Some(list_children(Path::new(&target))?)
        } else {
            None
        },
    };

    db.upsert_scheduled(std::slice::from_ref(&item))?;
    let children_display = match item.children {
        None => "None".to_string(),
        Some(list) => format!("{:?}", list), // или list.join(", "), если внутри String
    };

    println!(
        "Added:\npath: {}\nexp_date: {}\nitems_inside: {}",
        item.path.display(),
        item.expires_at,
        children_display
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir_in;

    #[test]
    fn adds_item_with_expiration_date() -> Result<()> {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let cwd = env::current_dir()?;
        let target = cwd.join("linux/LICENSE");
        run(
            AddArgs {
                target: target.to_string_lossy().into_owned(),
                date: Some("2029-12-12 12:12".to_owned()),
            },
            &mut db,
        )?;
        let items = db.list_scheduled().unwrap();
        assert_eq!(target, items[0].path);
        assert_eq!(parse_expires_at("2029-12-12 12:12")?, items[0].expires_at);

        Ok(())
    }

    #[test]
    fn stores_absolute_child_paths() -> Result<()> {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let temp = tempdir_in(".")?;
        let root = temp.path();
        let _ = fs::write(root.join("item1"), "item1");
        let _ = fs::write(root.join("item2"), "item2");
        run(
            AddArgs {
                target: root.file_name().unwrap().to_string_lossy().into_owned(),
                date: Some("2028-12-12 12:12".to_owned()),
            },
            &mut db,
        )?;
        let items = db.list_scheduled().unwrap();
        assert!(items[0].children.as_ref().unwrap()[0].is_absolute());
        assert!(items[0].children.as_ref().unwrap()[1].is_absolute());

        Ok(())
    }

    #[test]
    fn rejects_invalid_expiration_date() {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init().unwrap();
        let result = run(
            AddArgs {
                target: "/home/torvalueds/linux/README".to_owned(),
                date: Some("does anybody read this???".to_owned()),
            },
            &mut db,
        );
        assert!(result.is_err());
    }

    #[test]
    fn parses_valid_and_rejects_invalid_datetime() {
        let date1 = "2026-12-12 12:12";
        let date2 = "i love charli xcx";
        assert!(parse_expires_at(date1).is_ok());
        assert!(parse_expires_at(date2).is_err());
    }
}
