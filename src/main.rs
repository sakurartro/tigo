mod add;
mod database;
mod file_parsing;
mod status;
mod types;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use database::Database;
use std::{env, fs, path::PathBuf};
mod background_checker;
mod config;
mod file_checker;
mod service;

#[derive(Parser)]
#[command(name = "tigo")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Add(add::AddArgs),
    Run,
    Status(status::StatusArgs),
    Service(service::ServiceArgs),
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let home = env::var_os("HOME").context("HOME is not set")?;
    let data_dir = PathBuf::from(home).join(".local/share/tigo");
    fs::create_dir_all(&data_dir)?;
    let mut db = Database::new(&data_dir.join("main.db"))?;
    db.init_db()?;
    match cli.command {
        Commands::Add(args) => add::run(args, &mut db)?,
        Commands::Run => background_checker::run(&mut db)?,
        Commands::Status(args) => status::run(args, &mut db)?,
        Commands::Service(args) => service::run(args)?,
    }

    Ok(())
}
