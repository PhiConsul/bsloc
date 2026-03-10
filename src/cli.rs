use clap::Parser;
use std::path::PathBuf;

use crate::model::Category;

#[derive(Debug, Parser)]
#[command(
    name = "bsloc",
    about = "Count source lines of code with category/language breakdowns",
    version
)]
pub struct CliArgs {
    /// File or directory paths to scan.
    pub paths: Vec<PathBuf>,

    /// Emit pretty JSON output.
    #[arg(long)]
    pub json: bool,

    /// Include per-file details.
    #[arg(long)]
    pub files: bool,

    /// Include only files matching these globs.
    #[arg(long, value_name = "GLOB")]
    pub include: Vec<String>,

    /// Exclude files matching these globs.
    #[arg(long, value_name = "GLOB")]
    pub exclude: Vec<String>,

    /// Include only these categories.
    #[arg(long = "include-category", value_name = "CATEGORY", value_enum)]
    pub include_category: Vec<Category>,

    /// Exclude these categories.
    #[arg(long = "exclude-category", value_name = "CATEGORY", value_enum)]
    pub exclude_category: Vec<Category>,

    /// Follow symlinks while scanning.
    #[arg(long)]
    pub follow_symlinks: bool,

    /// Disable built-in default path exclusions.
    #[arg(long)]
    pub no_default_excludes: bool,

    /// Explicit config file path.
    #[arg(long, value_name = "PATH")]
    pub config: Option<PathBuf>,

    /// Disable config loading.
    #[arg(long)]
    pub no_config: bool,
}
