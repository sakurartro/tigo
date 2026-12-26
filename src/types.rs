use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    pub exp_date: DateTime<Utc>,
    pub items_inside: Option<Vec<PathBuf>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Match {
    pub path: PathBuf,
    pub line_num: i64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Failed {
    pub item: Item,
    pub num_matches: i64,
    pub matches: Vec<Match>,
}
