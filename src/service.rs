use anyhow::Context;
use anyhow::Result;
use clap::Args;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Args)]
pub(crate) struct ServiceArgs {
    #[arg(long)]
    setup: bool,
}

fn install_service() -> Result<()> {
    let unit_contents = "[Unit]
Description=Tigo background checker

[Service]
Type=simple
ExecStart=%h/.local/bin/tigo run
Restart=on-failure
RestartSec=2s

[Install]
WantedBy=default.target
";
    let home = env::var_os("HOME").context("HOME env var is not set")?;
    let service_dir = PathBuf::from(&home).join(".config/systemd/user");
    fs::create_dir_all(&service_dir)
        .with_context(|| format!("Failed to create directory {}", service_dir.display()))?;

    let service_path = service_dir.join("tigo-checker.service");
    fs::write(&service_path, unit_contents)
        .with_context(|| format!("Failed to create {}", service_path.display()))?;

    let reload_status = Command::new("systemctl")
        .arg("--user")
        .arg("daemon-reload")
        .stdout(Stdio::null())
        .status()
        .context("Failed to run systemctl --user daemon-reload")?;
    anyhow::ensure!(
        reload_status.success(),
        "systemctl --user daemon-reload failed: {reload_status}"
    );

    let enable_status = Command::new("systemctl")
        .arg("--user")
        .arg("enable")
        .arg("--now")
        .arg("tigo-checker.service")
        .stdout(Stdio::null())
        .status()
        .context("Failed to run systemctl --user enable --now")?;
    anyhow::ensure!(
        enable_status.success(),
        "systemctl --user enable --now failed: {enable_status}"
    );
    Ok(())
}

pub(crate) fn run(args: ServiceArgs) -> Result<()> {
    let ServiceArgs { setup } = args;
    if setup {
        install_service()?;
    }
    Ok(())
}
