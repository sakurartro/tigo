mod add;
mod database;
mod filesystem;
mod status;
mod types;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use database::Database;
use std::{env, fs, path::PathBuf};
mod config;
mod file_checker;
mod service;
mod worker;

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
    db.init()?;
    match cli.command {
        Commands::Add(args) => add::run(args, &mut db)?,
        Commands::Run => worker::run(&mut db)?,
        Commands::Status(args) => status::run(args, &mut db)?,
        Commands::Service(args) => service::run(args)?,
    }

    Ok(())
}
