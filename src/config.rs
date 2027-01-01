use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    #[serde(default)]
    pub(crate) search: SearchRoot,
}

#[derive(Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "root", rename_all = "snake_case")]
pub(crate) enum SearchRoot {
    #[default]
    Parent,
    Git,
    Directory {
        path: PathBuf,
    },
}

fn resolve_tilde(path: &Path) -> Result<PathBuf> {
    if let Ok(rest) = path.strip_prefix("~") {
        let home = std::env::var_os("HOME").context("HOME is not set")?;
        return Ok(std::path::absolute(PathBuf::from(home).join(rest))?);
    }
    Ok(std::path::absolute(path)?)
}

pub(crate) fn load_config(path: Option<&Path>) -> Result<Settings> {
    let mut cfg: Settings = if let Some(path) = path {
        confy::load_path(path)?
    } else {
        confy::load("tigo", "settings")?
    };

    if let SearchRoot::Directory { path } = &mut cfg.search {
        *path = resolve_tilde(path)?;
        ensure!(
            path.is_dir(),
            "Search path is not a directory: {}",
            path.display()
        );
    }
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_config_creatation_path() -> Result<()> {
        let temp = tempdir().unwrap();
        let cfg_path = temp.path().join("settings.toml");
        load_config(Some(&cfg_path))?;
        assert!(cfg_path.exists());
        Ok(())
    }

    #[test]
    fn test_update() -> Result<()> {
        let temp = tempdir().unwrap();
        let cfg_path = temp.path().join("settings.toml");
        let mut cfg = load_config(Some(&cfg_path))?;
        cfg.search = SearchRoot::Git;
        confy::store_path(&cfg_path, &cfg)?;
        let loaded = load_config(Some(&cfg_path))?;
        assert_eq!(loaded.search, SearchRoot::Git);
        cfg.search = SearchRoot::Parent;
        confy::store_path(&cfg_path, &cfg)?;
        let loaded = load_config(Some(&cfg_path))?;
        assert_eq!(loaded.search, SearchRoot::Parent);
        Ok(())
    }

    #[test]
    fn test_path_resolve() -> Result<()> {
        let temp = tempdir()?;
        let cfg_path = temp.path().join("settings.toml");
        let cfg = Settings {
            search: SearchRoot::Directory {
                path: PathBuf::from("~"),
            },
        };
        confy::store_path(&cfg_path, &cfg)?;

        let home = std::env::var_os("HOME").context("HOME is not set")?;
        assert_eq!(
            load_config(Some(&cfg_path))?.search,
            SearchRoot::Directory {
                path: std::path::absolute(PathBuf::from(home))?,
            }
        );
        Ok(())
    }

    #[test]
    fn test_unknown_field() -> Result<()> {
        let temp = tempdir()?;
        let cfg_path = temp.path().join("settings.toml");
        std::fs::write(&cfg_path, "[serach]\nroot = git\n")?;
        assert!(load_config(Some(&cfg_path)).is_err());
        Ok(())
    }
    #[test]
    fn test_unknown_key() -> Result<()> {
        let temp = tempdir()?;
        let cfg_path = temp.path().join("settings.toml");
        std::fs::write(&cfg_path, "[search]\nrot = git\n")?;
        assert!(load_config(Some(&cfg_path)).is_err());
        Ok(())
    }
    #[test]
    fn test_unknown_value() -> Result<()> {
        let temp = tempdir()?;
        let cfg_path = temp.path().join("settings.toml");
        std::fs::write(&cfg_path, "[search]\nroot = divectoru\n")?;
        assert!(load_config(Some(&cfg_path)).is_err());
        Ok(())
    }
}
