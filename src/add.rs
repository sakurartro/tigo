use crate::file_parsing::get_root_items;
use crate::{database::Database, types::Item};
use anyhow::Result;
use chrono::{DateTime, NaiveDateTime, Utc};
use clap::Args;
use cliclack::{input, multiselect};
use std::env;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub(crate) struct AddArgs {
    target: String,
    #[arg(long, short)]
    date: Option<String>,
}

fn parse_datetime(input: &str) -> Result<DateTime<Utc>> {
    let native = NaiveDateTime::parse_from_str(input, "%Y-%m-%d %H:%M")?;
    Ok(native.and_utc())
}

fn ask_datetime() -> Result<DateTime<Utc>> {
    let raw_date: String = input("Type a date in Y-M-D H:M format, ex: 2026-12-12 12:12")
        .validate(|val: &String| {
            if val.is_empty() {
                Err("Date is required!")
            } else if parse_datetime(val).is_err() {
                Err("Wrong format! Type a date in Y-M-D H:M format, ex: 2026-12-12 12:12")
            } else {
                Ok(())
            }
        })
        .interact()?;
    Ok(parse_datetime(&raw_date)?)
}

fn cwd_interactive_mode(db: &mut Database, cwd: &Path) -> Result<()> {
    let options: Vec<(PathBuf, String, &str)> = get_root_items(cwd)?
        .into_iter()
        .map(|p| {
            let label = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            (p, label, "")
        })
        .collect();
    if options.is_empty() {
        cliclack::outro_cancel("There are no elements in current working directory");
        return Ok(());
    }
    let selected: Vec<PathBuf> = multiselect("Choose items").items(&options).interact()?;

    let datetime: DateTime<Utc> = ask_datetime()?;

    let items: Result<Vec<Item>> = selected
        .into_iter()
        .map(|x| {
            let items_inside = if x.is_dir() {
                Some(get_root_items(&x)?)
            } else {
                None
            };

            Ok(Item {
                path: std::path::absolute(&x)?,
                exp_date: datetime,
                items_inside: items_inside,
            })
        })
        .collect();

    let items = items?;

    db.insert_items_into_db(&items)?;

    for item in items {
        let inside_str = match item.items_inside {
            None => "None".to_string(),
            Some(list) => format!("{:?}", list), // или list.join(", "), если внутри String
        };

        println!(
            "Added:\npath: {}\nexp_date: {}\nitems_inside: {}",
            item.path.display(),
            item.exp_date,
            inside_str
        );
    }

    Ok(())
}

pub(crate) fn run(args: AddArgs, db: &mut Database) -> Result<()> {
    let AddArgs { target, date } = args;
    if target == "." {
        let cwd = env::current_dir()?;
        cwd_interactive_mode(db, &cwd)?;
        return Ok(());
    }

    let datetime = if let Some(dt) = &date {
        parse_datetime(dt)?
    } else {
        ask_datetime()?
    };

    let item = Item {
        path: std::path::absolute(&target)?,
        exp_date: datetime,
        items_inside: if PathBuf::from(target.clone()).is_dir() {
            Some(get_root_items(&Path::new(&target))?)
        } else {
            None
        },
    };

    db.insert_items_into_db(&vec![item.clone()])?;
    let inside_str = match item.items_inside {
        None => "None".to_string(),
        Some(list) => format!("{:?}", list), // или list.join(", "), если внутри String
    };

    println!(
        "Added:\npath: {}\nexp_date: {}\nitems_inside: {}",
        item.path.display(),
        item.exp_date,
        inside_str
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_date() -> Result<()> {
        let mut db = Database::new(Path::new(":memory:")).unwrap();
        db.init_db().unwrap();
        run(
            AddArgs {
                target: "LICENSE".to_owned(),
                date: Some("2029-12-12 12:12".to_owned()),
            },
            &mut db,
        )?;
        let items = db.list_scheduled_items().unwrap();
        assert_eq!(PathBuf::from("LICENSE"), items[0].path);
        assert_eq!(parse_datetime("2029-12-12 12:12")?, items[0].exp_date);

        Ok(())
    }
}
