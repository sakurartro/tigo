use crate::types::Match;
use anyhow::Result;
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

fn check_rg() -> bool {
    Command::new("rg")
        .arg("--version")
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn check_grep() -> bool {
    Command::new("grep")
        .arg("--version")
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn check_using_rg(root: &Path, query: &str) -> Result<Vec<Match>> {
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
    let mut matches: Vec<Match> = vec![];
    for line in stdout.lines() {
        let Some((path, rest)) = line.split_once("\0") else {
            continue;
        };
        let Some((line_num_str, text)) = rest.split_once(":") else {
            continue;
        };
        let Ok(line_num) = line_num_str.parse::<i64>() else {
            continue;
        };
        let _match = Match {
            path: PathBuf::from(path),
            line_num: line_num,
            text: String::from(text),
        };
        matches.push(_match);
    }
    Ok(matches)
}

fn check_using_grep(root: &Path, query: &str) -> Result<Vec<Match>> {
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
    let mut matches: Vec<Match> = vec![];
    for line in stdout.lines() {
        let Some((path, rest)) = line.split_once("\0") else {
            continue;
        };
        let Some((line_num_str, text)) = rest.split_once(":") else {
            continue;
        };
        let Ok(line_num) = line_num_str.parse::<i64>() else {
            continue;
        };
        let _match = Match {
            path: PathBuf::from(path),
            line_num: line_num,
            text: String::from(text),
        };
        matches.push(_match);
    }
    Ok(matches)
}

pub fn find_matches(root: &Path, query: &str) -> Result<Vec<Match>> {
    if check_rg() {
        return check_using_rg(root, query);
    } else if check_grep() {
        return check_using_grep(root, query);
    } else {
        return Err(anyhow::anyhow!("ripgrep and grep not found!"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use std::io;
    #[test]
    fn test_rg_search() -> Result<()> {
        fs::create_dir_all("LOL_rg")?;
        fs::write("LOL_rg/xd.txt", "ferris is cool!\n")?;
        let root = env::current_dir()?.join("LOL_rg");
        let matches = check_using_rg(&root, "ferris")?;
        fs::remove_file(&root.join("xd.txt"));
        fs::remove_dir_all(&root);
        assert_eq!(matches[0].path, root.join("xd.txt"));
        assert_eq!(matches[0].line_num, 1);
        assert_eq!(matches[0].text, "ferris is cool!");
        Ok(())
    }
    #[test]
    fn test_grep_search() -> Result<()> {
        fs::create_dir_all("LOL_grep");
        fs::write("LOL_grep/test.txt", "pls star this repo\n")?;
        let root = env::current_dir()?.join("LOL_grep");
        let matches = check_using_grep(&root, "star")?;
        fs::remove_file(&root.join("test.txt"));
        fs::remove_dir_all(&root);
        assert_eq!(matches[0].path, root.join("test.txt"));
        assert_eq!(matches[0].line_num, 1);
        assert_eq!(matches[0].text, "pls star this repo");

        Ok(())
    }

    #[test]
    fn test_search() -> Result<()> {
        fs::create_dir_all("LOL_basic");
        fs::write("LOL_basic/ferris.txt", "lmao\n")?;
        let root = env::current_dir()?.join("LOL_basic");
        let matches = find_matches(&root, "lmao")?;
        fs::remove_file(&root.join("ferris.txt"));
        fs::remove_dir_all(&root);
        assert_eq!(matches[0].path, root.join("ferris.txt"));
        assert_eq!(matches[0].line_num, 1);
        assert_eq!(matches[0].text, "lmao");

        Ok(())
    }
}
