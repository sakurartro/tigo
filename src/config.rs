use anyhow::{Context, Result};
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
    let mut config: Settings = if let Some(path) = path {
        confy::load_path(path)?
    } else {
        confy::load("tigo", "settings")?
    };

    if let SearchRoot::Directory { path } = &mut config.search {
        *path = resolve_tilde(path)?;
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_missing_config_file() -> Result<()> {
        let temp = tempdir().unwrap();
        let config_path = temp.path().join("settings.toml");
        load_config(Some(&config_path))?;
        assert!(config_path.exists());
        Ok(())
    }

    #[test]
    fn persists_search_root_changes() -> Result<()> {
        let temp = tempdir().unwrap();
        let config_path = temp.path().join("settings.toml");
        let mut config = load_config(Some(&config_path))?;
        config.search = SearchRoot::Git;
        confy::store_path(&config_path, &config)?;
        let loaded = load_config(Some(&config_path))?;
        assert_eq!(loaded.search, SearchRoot::Git);
        config.search = SearchRoot::Parent;
        confy::store_path(&config_path, &config)?;
        let loaded = load_config(Some(&config_path))?;
        assert_eq!(loaded.search, SearchRoot::Parent);
        Ok(())
    }

    #[test]
    fn expands_home_directory() -> Result<()> {
        let temp = tempdir()?;
        let config_path = temp.path().join("settings.toml");
        let config = Settings {
            search: SearchRoot::Directory {
                path: PathBuf::from("~"),
            },
        };
        confy::store_path(&config_path, &config)?;

        let home = std::env::var_os("HOME").context("HOME is not set")?;
        assert_eq!(
            load_config(Some(&config_path))?.search,
            SearchRoot::Directory {
                path: std::path::absolute(PathBuf::from(home))?,
            }
        );
        Ok(())
    }

    #[test]
    fn rejects_unknown_section() -> Result<()> {
        let temp = tempdir()?;
        let config_path = temp.path().join("settings.toml");
        std::fs::write(&config_path, "[serach]\nroot = git\n")?;
        assert!(load_config(Some(&config_path)).is_err());
        Ok(())
    }
    #[test]
    fn rejects_unknown_key() -> Result<()> {
        let temp = tempdir()?;
        let config_path = temp.path().join("settings.toml");
        std::fs::write(&config_path, "[search]\nrot = git\n")?;
        assert!(load_config(Some(&config_path)).is_err());
        Ok(())
    }
    #[test]
    fn rejects_unknown_root_value() -> Result<()> {
        let temp = tempdir()?;
        let config_path = temp.path().join("settings.toml");
        std::fs::write(&config_path, "[search]\nroot = divectoru\n")?;
        assert!(load_config(Some(&config_path)).is_err());
        Ok(())
    }
}
