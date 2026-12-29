mod add;
mod database;
mod file_parsing;
mod types;
use anyhow::Result;
use clap::{Parser, Subcommand};
use database::Database;
use std::path::Path;
mod background_checker;
mod file_checker;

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
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let path = Path::new("/home/sakurartro/.local/share/tigo/main.db");
    let mut db = Database::new(&path)?;
    match cli.command {
        Commands::Add(args) => add::run(args, &mut db)?,
        Commands::Run => background_checker::run()?,
    }

    Ok(())
}
