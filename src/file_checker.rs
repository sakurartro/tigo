use crate::config::{SearchRoot, Settings};
use crate::types::ReferenceMatch;
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};
use std::process::Command;

const IGNORE_DIRS: &[&str] = &[
    ".git",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    "build",
    "dist",
    "target",
    "node_modules",
];
const IGNORE_FILES: &[&str] = &["*.ignore", "*.log", "*.lock"];

fn find_git_root(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}

pub fn resolve_search_root(path: &Path, cfg: &Settings) -> Result<PathBuf> {
    let root = match &cfg.search {
        SearchRoot::Parent => path
            .parent()
            .context("I dont have parent dir")?
            .to_path_buf(),
        SearchRoot::Git => find_git_root(path).context("I dont have git repo")?,
        SearchRoot::Directory { path } => path.clone(),
    };
    ensure!(
        root.is_dir(),
        "Search path is not a directory: {}",
        root.display()
    );
    Ok(root)
}

fn is_rg_available() -> bool {
    Command::new("rg")
        .arg("--version")
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn is_grep_available() -> bool {
    Command::new("grep")
        .arg("--version")
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn search_with_rg(root: &Path, query: &str) -> Result<Vec<ReferenceMatch>> {
    let mut cmd = Command::new("rg");
    cmd.args([
        "-F",
        "--line-number",
        "--no-heading",
        "--color=never",
        "--null",
    ]);
    for pattern in IGNORE_DIRS {
        cmd.arg(format!("--glob=!{pattern}/"));
    }
    for pattern in IGNORE_FILES {
        cmd.arg(format!("--glob=!{pattern}"));
    }
    cmd.arg("--").arg(query).arg(root);
    let output = cmd.output()?;
    match output.status.code() {
        Some(0) => Ok(()),
        Some(1) => return Ok(Vec::new()),
        _ => Err(anyhow::anyhow!("ripgrep error, {}", output.status)),
    }?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut matches: Vec<ReferenceMatch> = vec![];
    for line in stdout.lines() {
        let Some((path, match_data)) = line.split_once("\0") else {
            continue;
        };
        let Some((line_number_str, text)) = match_data.split_once(":") else {
            continue;
        };
        let Ok(line_number) = line_number_str.parse::<i64>() else {
            continue;
        };
        let reference = ReferenceMatch {
            path: PathBuf::from(path),
            line_number,
            text: String::from(text),
        };
        matches.push(reference);
    }
    Ok(matches)
}

fn search_with_grep(root: &Path, query: &str) -> Result<Vec<ReferenceMatch>> {
    let mut cmd = Command::new("grep");
    cmd.args(["-rnIFZ", "--color=never"]);
    for pattern in IGNORE_FILES {
        cmd.arg(format!("--exclude={pattern}"));
    }
    for pattern in IGNORE_DIRS {
        cmd.arg(format!("--exclude-dir={pattern}"));
    }
    cmd.arg("--").arg(query).arg(root);
    let output = cmd.output()?;
    match output.status.code() {
        Some(1) => return Ok(Vec::new()),
        Some(0) => Ok(()),
        _ => Err(anyhow::anyhow!("grep error: {}", output.status)),
    }?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut matches: Vec<ReferenceMatch> = vec![];
    for line in stdout.lines() {
        let Some((path, match_data)) = line.split_once("\0") else {
            continue;
        };
        let Some((line_number_str, text)) = match_data.split_once(":") else {
            continue;
        };
        let Ok(line_number) = line_number_str.parse::<i64>() else {
            continue;
        };
        let reference = ReferenceMatch {
            path: PathBuf::from(path),
            line_number,
            text: String::from(text),
        };
        matches.push(reference);
    }
    Ok(matches)
}

pub fn find_references(root: &Path, query: &str) -> Result<Vec<ReferenceMatch>> {
    if is_rg_available() {
        search_with_rg(root, query)
    } else if is_grep_available() {
        search_with_grep(root, query)
    } else {
        Err(anyhow::anyhow!("ripgrep and grep not found!"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_config;
    use confy::store_path;
    use std::fs;
    use tempfile::tempdir;
    #[test]
    fn finds_references_with_rg() -> Result<()> {
        if !is_rg_available() {
            return Ok(());
        }
        let temp = tempdir()?;
        let root = temp.path();
        fs::write(root.join("xd.txt"), "ferris is cool!\n")?;
        let matches = search_with_rg(root, "ferris")?;
        assert_eq!(matches[0].path, root.join("xd.txt"));
        assert_eq!(matches[0].line_number, 1);
        assert_eq!(matches[0].text, "ferris is cool!");
        Ok(())
    }
    #[test]
    fn finds_references_with_grep() -> Result<()> {
        if !is_grep_available() {
            return Ok(());
        }
        let temp = tempdir()?;
        let root = temp.path();
        fs::write(root.join("test.txt"), "pls star this repo\n")?;
        let matches = search_with_grep(root, "star")?;
        let _ = fs::remove_file(root.join("test.txt"));
        let _ = fs::remove_dir_all(root);
        assert_eq!(matches[0].path, root.join("test.txt"));
        assert_eq!(matches[0].line_number, 1);
        assert_eq!(matches[0].text, "pls star this repo");

        Ok(())
    }

    #[test]
    fn finds_references() -> Result<()> {
        let temp = tempdir()?;
        let root = temp.path();
        fs::write(root.join("ferris.txt"), "lmao\n")?;
        let matches = find_references(root, "lmao")?;
        let _ = fs::remove_file(root.join("ferris.txt"));
        let _ = fs::remove_dir_all(root);
        assert_eq!(matches[0].path, root.join("ferris.txt"));
        assert_eq!(matches[0].line_number, 1);
        assert_eq!(matches[0].text, "lmao");

        Ok(())
    }

    #[test]
    fn resolves_git_root() -> Result<()> {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let config_path = temp.path().join("settings.toml");
        let mut cfg = load_config(Some(&config_path)).unwrap();
        //git
        cfg.search = SearchRoot::Git;
        store_path(&config_path, &cfg).unwrap();
        fs::create_dir_all(root.join("test_git")).unwrap();
        fs::create_dir_all(root.join("test_git/.git")).unwrap();
        fs::create_dir_all(root.join("test_git/LOL")).unwrap();
        fs::write(root.join("test_git/LOL/hi.txt"), "HI").unwrap();
        assert_eq!(
            root.join("test_git"),
            resolve_search_root(
                &root.join("test_git/LOL/hi.txt"),
                &load_config(Some(&config_path)).unwrap()
            )?
        );
        Ok(())
    }

    #[test]
    fn resolves_parent_root() -> Result<()> {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let config_path = root.join("settings.toml");
        let mut cfg = load_config(Some(&config_path)).unwrap();
        cfg.search = SearchRoot::Parent;
        store_path(&config_path, &cfg).unwrap();
        fs::create_dir_all(root.join("test1")).unwrap();
        fs::create_dir_all(root.join("test1/test2")).unwrap();
        fs::write(root.join("test1/test2/HI.txt"), "Ayesha Nicole Smith HI!").unwrap();
        assert_eq!(
            root.join("test1/test2"),
            resolve_search_root(
                &root.join("test1/test2/HI.txt"),
                &load_config(Some(&config_path)).unwrap()
            )?
        );
        Ok(())
    }

    #[test]
    fn resolves_configured_root() -> Result<()> {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let config_path = root.join("settings.toml");
        let mut cfg = load_config(Some(&config_path)).unwrap();
        cfg.search = SearchRoot::Directory {
            path: root.join("check/"),
        };
        store_path(&config_path, &cfg).unwrap();
        fs::write(root.join("hi.txt"), "HI").unwrap();
        fs::create_dir_all(root.join("check")).unwrap();
        assert_eq!(
            root.join("check"),
            resolve_search_root(
                &root.join("hi.txt"),
                &load_config(Some(&config_path)).unwrap()
            )?
        );
        Ok(())
    }
}
