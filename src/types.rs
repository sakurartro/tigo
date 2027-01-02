use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledItem {
    pub path: PathBuf,
    pub expires_at: DateTime<Utc>,
    pub children: Option<Vec<PathBuf>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceMatch {
    pub path: PathBuf,
    pub line_number: i64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockedItem {
    pub item: ScheduledItem,
    pub matches: Vec<ReferenceMatch>,
}
