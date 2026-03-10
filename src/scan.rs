use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::classifier::classify_content;
use crate::error::BslocError;
use crate::language::{apply_category_overrides, detect};
use crate::model::{
    Category, FileReport, GroupReport, LineBuckets, ReportCounts, ReportMeta, ScanReport, Settings,
};

pub struct ScanOutcome {
    pub report: ScanReport,
    pub warnings: Vec<String>,
}

struct Aggregate {
    scanned_files: u64,
    skipped_files: u64,
    totals: LineBuckets,
    by_category: HashMap<Category, (u64, LineBuckets)>,
    by_language: HashMap<String, (u64, LineBuckets)>,
    files: Vec<FileReport>,
}

impl Aggregate {
    fn new() -> Self {
        Self {
            scanned_files: 0,
            skipped_files: 0,
            totals: LineBuckets::default(),
            by_category: HashMap::new(),
            by_language: HashMap::new(),
            files: Vec::new(),
        }
    }

    fn add_file(&mut self, file: FileReport, include_file_details: bool) {
        self.scanned_files += 1;
        self.totals += file.buckets;

        self.by_category
            .entry(file.category)
            .and_modify(|(files, buckets)| {
                *files += 1;
                *buckets += file.buckets;
            })
            .or_insert((1, file.buckets));

        self.by_language
            .entry(file.language.clone())
            .and_modify(|(files, buckets)| {
                *files += 1;
                *buckets += file.buckets;
            })
            .or_insert((1, file.buckets));

        if include_file_details {
            self.files.push(file);
        }
    }
}

struct ScanContext<'a> {
    settings: &'a Settings,
    cwd: PathBuf,
    include_globs: Option<GlobSet>,
    exclude_globs: Option<GlobSet>,
    visited_dirs: HashSet<PathBuf>,
    warnings: Vec<String>,
}

pub fn scan(settings: &Settings) -> Result<ScanOutcome> {
    let cwd = std::env::current_dir()?;
    let include_globs = compile_globs(&settings.include)?;
    let exclude_globs = compile_globs(&settings.exclude)?;

    let mut aggregate = Aggregate::new();
    let mut context = ScanContext {
        settings,
        cwd,
        include_globs,
        exclude_globs,
        visited_dirs: HashSet::new(),
        warnings: Vec::new(),
    };

    for input_path in &settings.paths {
        let absolute = absolutize(input_path, &context.cwd);
        if !absolute.exists() {
            return Err(BslocError::MissingPath(input_path.clone()).into());
        }

        let root = infer_root_for_path(&absolute);
        walk_path(&absolute, &root, &mut context, &mut aggregate);
    }

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut files = aggregate.files;
    files.sort_by(|a, b| a.path.cmp(&b.path));

    let report = ScanReport {
        meta: ReportMeta {
            paths: settings
                .paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
            scanned_at_unix: timestamp,
            settings: settings.snapshot(),
        },
        counts: ReportCounts {
            scanned_files: aggregate.scanned_files,
            skipped_files: aggregate.skipped_files,
        },
        totals: aggregate.totals,
        by_category: to_sorted_category_groups(aggregate.by_category),
        by_language: to_sorted_language_groups(aggregate.by_language),
        files: if settings.files { Some(files) } else { None },
    };

    Ok(ScanOutcome {
        report,
        warnings: context.warnings,
    })
}

fn walk_path(path: &Path, root: &Path, context: &mut ScanContext<'_>, aggregate: &mut Aggregate) {
    let symlink_meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) => {
            aggregate.skipped_files += 1;
            context
                .warnings
                .push(format!("failed to stat {}: {}", path.display(), err));
            return;
        }
    };

    let is_symlink = symlink_meta.file_type().is_symlink();
    if is_symlink && !context.settings.follow_symlinks {
        aggregate.skipped_files += 1;
        return;
    }

    let metadata = if is_symlink {
        match fs::metadata(path) {
            Ok(meta) => meta,
            Err(err) => {
                aggregate.skipped_files += 1;
                context.warnings.push(format!(
                    "failed to read symlink target {}: {}",
                    path.display(),
                    err
                ));
                return;
            }
        }
    } else {
        symlink_meta
    };

    if metadata.is_dir() {
        walk_dir(path, root, context, aggregate);
        return;
    }

    if metadata.is_file() {
        process_file(path, root, context, aggregate);
    }
}

fn walk_dir(path: &Path, root: &Path, context: &mut ScanContext<'_>, aggregate: &mut Aggregate) {
    let relative = normalized_relative(path, root);
    if should_skip_dir(&relative, context) {
        return;
    }

    if context.settings.follow_symlinks {
        if let Ok(canon) = fs::canonicalize(path) {
            if !context.visited_dirs.insert(canon) {
                return;
            }
        }
    }

    let read_dir = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(err) => {
            context.warnings.push(format!(
                "failed to read directory {}: {}",
                path.display(),
                err
            ));
            return;
        }
    };

    let mut entries = Vec::new();
    for entry in read_dir {
        match entry {
            Ok(item) => entries.push(item),
            Err(err) => {
                context.warnings.push(format!(
                    "failed to enumerate in {}: {}",
                    path.display(),
                    err
                ));
            }
        }
    }

    entries.sort_by_key(|entry| entry.path());
    for entry in entries {
        walk_path(&entry.path(), root, context, aggregate);
    }
}

fn process_file(
    path: &Path,
    root: &Path,
    context: &mut ScanContext<'_>,
    aggregate: &mut Aggregate,
) {
    let relative = normalized_relative(path, root);
    if should_skip_file(&relative, context) {
        aggregate.skipped_files += 1;
        return;
    }

    let detection = detect(path);
    let category = apply_category_overrides(&relative, detection.base_category);

    if !context.settings.include_categories.is_empty()
        && !context.settings.include_categories.contains(&category)
    {
        aggregate.skipped_files += 1;
        return;
    }

    if context.settings.exclude_categories.contains(&category) {
        aggregate.skipped_files += 1;
        return;
    }

    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) => {
            aggregate.skipped_files += 1;
            context
                .warnings
                .push(format!("failed to read file {}: {}", path.display(), err));
            return;
        }
    };

    if bytes.contains(&0) {
        aggregate.skipped_files += 1;
        return;
    }

    let content = String::from_utf8_lossy(&bytes);
    let buckets = classify_content(&content, detection.spec);
    let display_path = normalized_relative(path, &context.cwd);

    let file = FileReport {
        path: display_path,
        language: detection.language.to_string(),
        category,
        buckets,
    };

    aggregate.add_file(file, context.settings.files);
}

fn should_skip_dir(relative: &str, context: &ScanContext<'_>) -> bool {
    if !context.settings.no_default_excludes && path_has_default_excluded_component(relative) {
        return true;
    }

    if let Some(excludes) = &context.exclude_globs {
        if excludes.is_match(relative) {
            return true;
        }
    }

    false
}

fn should_skip_file(relative: &str, context: &ScanContext<'_>) -> bool {
    if !context.settings.no_default_excludes && path_has_default_excluded_component(relative) {
        return true;
    }

    if let Some(excludes) = &context.exclude_globs {
        if excludes.is_match(relative) {
            return true;
        }
    }

    if let Some(includes) = &context.include_globs {
        includes.is_empty() || !includes.is_match(relative)
    } else {
        false
    }
}

fn infer_root_for_path(path: &Path) -> PathBuf {
    let metadata = fs::metadata(path);
    match metadata {
        Ok(meta) if meta.is_dir() => path.to_path_buf(),
        _ => path
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf),
    }
}

fn compile_globs(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }

    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(pattern).map_err(|source| BslocError::InvalidGlob {
            pattern: pattern.clone(),
            source,
        })?;
        builder.add(glob);
    }

    Ok(Some(builder.build()?))
}

fn to_sorted_category_groups(map: HashMap<Category, (u64, LineBuckets)>) -> Vec<GroupReport> {
    let mut groups: Vec<GroupReport> = map
        .into_iter()
        .map(|(category, (files, buckets))| GroupReport {
            key: category.as_str().to_string(),
            files,
            buckets,
        })
        .collect();

    sort_groups(&mut groups);
    groups
}

fn to_sorted_language_groups(map: HashMap<String, (u64, LineBuckets)>) -> Vec<GroupReport> {
    let mut groups: Vec<GroupReport> = map
        .into_iter()
        .map(|(language, (files, buckets))| GroupReport {
            key: language,
            files,
            buckets,
        })
        .collect();

    sort_groups(&mut groups);
    groups
}

fn sort_groups(groups: &mut [GroupReport]) {
    groups.sort_by(|a, b| {
        b.buckets
            .code
            .cmp(&a.buckets.code)
            .then_with(|| b.buckets.total.cmp(&a.buckets.total))
            .then_with(|| a.key.cmp(&b.key))
    });
}

fn path_has_default_excluded_component(path: &str) -> bool {
    path.split('/').any(|component| {
        if component.is_empty() {
            return false;
        }

        if component.starts_with('.') && component != "." && component != ".." {
            return true;
        }

        let lower = component.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            ".git"
                | ".hg"
                | ".svn"
                | "target"
                | "node_modules"
                | "dist"
                | "build"
                | "out"
                | ".cache"
                | ".venv"
                | "venv"
                | "__pycache__"
                | "coverage"
        )
    })
}

fn normalized_relative(path: &Path, root: &Path) -> String {
    if let Ok(relative) = path.strip_prefix(root) {
        normalize_path(relative)
    } else {
        normalize_path(path)
    }
}

fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn absolutize(path: &Path, cwd: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_excludes_match_hidden_and_target() {
        assert!(path_has_default_excluded_component(".git/config"));
        assert!(path_has_default_excluded_component("foo/target/debug/app"));
        assert!(path_has_default_excluded_component("foo/.hidden/file.txt"));
        assert!(!path_has_default_excluded_component("src/main.rs"));
    }
}
