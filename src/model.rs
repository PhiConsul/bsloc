use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::{AddAssign, Sub};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ValueEnum,
)]
#[serde(rename_all = "lowercase")]
#[clap(rename_all = "lower")]
pub enum Category {
    Source,
    Test,
    Docs,
    Build,
    Config,
    Scripts,
    Generated,
    Unknown,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Test => "test",
            Self::Docs => "docs",
            Self::Build => "build",
            Self::Config => "config",
            Self::Scripts => "scripts",
            Self::Generated => "generated",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineBuckets {
    pub code: u64,
    pub blank: u64,
    pub line_comment: u64,
    pub block_comment: u64,
    pub doc_comment: u64,
    pub mixed: u64,
    pub total: u64,
}

impl AddAssign for LineBuckets {
    fn add_assign(&mut self, rhs: Self) {
        self.code += rhs.code;
        self.blank += rhs.blank;
        self.line_comment += rhs.line_comment;
        self.block_comment += rhs.block_comment;
        self.doc_comment += rhs.doc_comment;
        self.mixed += rhs.mixed;
        self.total += rhs.total;
    }
}

impl Sub for LineBuckets {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self {
            code: self.code.saturating_sub(rhs.code),
            blank: self.blank.saturating_sub(rhs.blank),
            line_comment: self.line_comment.saturating_sub(rhs.line_comment),
            block_comment: self.block_comment.saturating_sub(rhs.block_comment),
            doc_comment: self.doc_comment.saturating_sub(rhs.doc_comment),
            mixed: self.mixed.saturating_sub(rhs.mixed),
            total: self.total.saturating_sub(rhs.total),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileReport {
    pub path: String,
    pub language: String,
    pub category: Category,
    pub buckets: LineBuckets,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupReport {
    pub key: String,
    pub files: u64,
    pub buckets: LineBuckets,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsSnapshot {
    pub paths: Vec<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub include_categories: Vec<Category>,
    pub exclude_categories: Vec<Category>,
    pub follow_symlinks: bool,
    pub no_default_excludes: bool,
    pub files: bool,
    pub json: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportMeta {
    pub paths: Vec<String>,
    pub scanned_at_unix: u64,
    pub settings: SettingsSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportCounts {
    pub scanned_files: u64,
    pub skipped_files: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub meta: ReportMeta,
    pub counts: ReportCounts,
    pub totals: LineBuckets,
    pub by_category: Vec<GroupReport>,
    pub by_language: Vec<GroupReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<FileReport>>,
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub paths: Vec<std::path::PathBuf>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub include_categories: Vec<Category>,
    pub exclude_categories: Vec<Category>,
    pub follow_symlinks: bool,
    pub no_default_excludes: bool,
    pub files: bool,
    pub json: bool,
}

impl Settings {
    pub fn snapshot(&self) -> SettingsSnapshot {
        SettingsSnapshot {
            paths: self
                .paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
            include: self.include.clone(),
            exclude: self.exclude.clone(),
            include_categories: self.include_categories.clone(),
            exclude_categories: self.exclude_categories.clone(),
            follow_symlinks: self.follow_symlinks,
            no_default_excludes: self.no_default_excludes,
            files: self.files,
            json: self.json,
        }
    }
}
