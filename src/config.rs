use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::cli::CliArgs;
use crate::error::BslocError;
use crate::model::{Category, Settings};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    include: Option<Vec<String>>,
    exclude: Option<Vec<String>>,
    include_categories: Option<Vec<Category>>,
    exclude_categories: Option<Vec<Category>>,
    follow_symlinks: Option<bool>,
    no_default_excludes: Option<bool>,
    files: Option<bool>,
    json: Option<bool>,
}

pub fn resolve_settings(cli: CliArgs) -> Result<Settings> {
    if cli.no_config && cli.config.is_some() {
        bail!("--config cannot be used together with --no-config");
    }

    let paths = resolve_paths(cli.paths.clone());
    let file_config = load_config(&cli, &paths)?;

    let include = choose_list(&cli.include, file_config.include);
    let exclude = choose_list(&cli.exclude, file_config.exclude);
    let include_categories =
        choose_category_list(&cli.include_category, file_config.include_categories);
    let exclude_categories =
        choose_category_list(&cli.exclude_category, file_config.exclude_categories);

    Ok(Settings {
        paths,
        include,
        exclude,
        include_categories,
        exclude_categories,
        follow_symlinks: cli.follow_symlinks || file_config.follow_symlinks.unwrap_or(false),
        no_default_excludes: cli.no_default_excludes
            || file_config.no_default_excludes.unwrap_or(false),
        files: cli.files || file_config.files.unwrap_or(false),
        json: cli.json || file_config.json.unwrap_or(false),
    })
}

fn resolve_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    if paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        paths
    }
}

fn choose_list(cli_values: &[String], cfg_values: Option<Vec<String>>) -> Vec<String> {
    if !cli_values.is_empty() {
        cli_values.to_vec()
    } else {
        cfg_values.unwrap_or_default()
    }
}

fn choose_category_list(
    cli_values: &[Category],
    cfg_values: Option<Vec<Category>>,
) -> Vec<Category> {
    if !cli_values.is_empty() {
        cli_values.to_vec()
    } else {
        cfg_values.unwrap_or_default()
    }
}

fn load_config(cli: &CliArgs, paths: &[PathBuf]) -> Result<FileConfig> {
    if cli.no_config {
        return Ok(FileConfig::default());
    }

    if let Some(config_path) = &cli.config {
        return read_config(config_path);
    }

    let root = infer_scan_root(paths);
    let candidate = root.join(".bsloc.toml");
    if candidate.exists() {
        read_config(&candidate)
    } else {
        Ok(FileConfig::default())
    }
}

fn infer_scan_root(paths: &[PathBuf]) -> PathBuf {
    if paths.len() != 1 {
        return PathBuf::from(".");
    }

    let path = &paths[0];
    let metadata = fs::metadata(path);
    match metadata {
        Ok(meta) if meta.is_dir() => path.clone(),
        Ok(_) => path
            .parent()
            .map_or_else(|| Path::new(".").to_path_buf(), Path::to_path_buf),
        Err(_) => path
            .parent()
            .map_or_else(|| Path::new(".").to_path_buf(), Path::to_path_buf),
    }
}

fn read_config(path: &Path) -> Result<FileConfig> {
    let content = fs::read_to_string(path).map_err(|source| BslocError::ConfigRead {
        path: path.to_path_buf(),
        source,
    })?;

    toml::from_str::<FileConfig>(&content)
        .map_err(|source| BslocError::ConfigParse {
            path: path.to_path_buf(),
            source,
        })
        .with_context(|| format!("while loading config {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_list_overrides_config_list() {
        let cli = vec!["src/**".to_string()];
        let cfg = Some(vec!["tests/**".to_string()]);
        assert_eq!(choose_list(&cli, cfg), vec!["src/**"]);
    }

    #[test]
    fn config_list_used_when_cli_not_set() {
        let cli: Vec<String> = vec![];
        let cfg = Some(vec!["tests/**".to_string()]);
        assert_eq!(choose_list(&cli, cfg), vec!["tests/**"]);
    }
}
