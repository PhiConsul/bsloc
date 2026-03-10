use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bsloc::cli::CliArgs;
use bsloc::execute;
use clap::Parser;

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("bsloc-test-{}-{}", std::process::id(), stamp));
        fs::create_dir_all(&path).expect("create test dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn write(&self, rel: &str, content: &str) {
        let file_path = self.path.join(rel);
        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(file_path, content).expect("write file");
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run_args(args: &[String]) -> bsloc::ExecutionResult {
    let cli = CliArgs::parse_from(args);
    execute(cli).expect("execute bsloc")
}

#[test]
fn scans_single_file_with_detailed_buckets() {
    let dir = TestDir::new();
    dir.write(
        "main.rs",
        "fn main() {}\n\n// comment\n/* block\nstill */\n/// docs\nlet x = 1; // trailing\n",
    );

    let args = vec![
        "bsloc".to_string(),
        dir.path().join("main.rs").to_string_lossy().to_string(),
    ];

    let result = run_args(&args);
    assert_eq!(result.report.counts.scanned_files, 1);
    assert_eq!(result.report.totals.code, 1);
    assert_eq!(result.report.totals.blank, 1);
    assert_eq!(result.report.totals.line_comment, 1);
    assert_eq!(result.report.totals.block_comment, 2);
    assert_eq!(result.report.totals.doc_comment, 1);
    assert_eq!(result.report.totals.mixed, 1);
    assert_eq!(result.report.totals.total, 7);
}

#[test]
fn skips_common_noise_by_default() {
    let dir = TestDir::new();
    dir.write("src/main.rs", "fn main() {}\n");
    dir.write("target/generated.rs", "fn generated() {}\n");

    let args = vec![
        "bsloc".to_string(),
        dir.path().to_string_lossy().to_string(),
    ];

    let result = run_args(&args);
    assert_eq!(result.report.counts.scanned_files, 1);
    assert_eq!(result.report.totals.total, 1);
}

#[test]
fn no_default_excludes_includes_target_tree() {
    let dir = TestDir::new();
    dir.write("src/main.rs", "fn main() {}\n");
    dir.write("target/generated.rs", "fn generated() {}\n");

    let args = vec![
        "bsloc".to_string(),
        dir.path().to_string_lossy().to_string(),
        "--no-default-excludes".to_string(),
    ];

    let result = run_args(&args);
    assert_eq!(result.report.counts.scanned_files, 2);
    assert_eq!(result.report.totals.total, 2);
}

#[test]
fn supports_glob_and_category_filters() {
    let dir = TestDir::new();
    dir.write("src/main.rs", "fn main() {}\n");
    dir.write("tests/test_main.rs", "fn test_it() {}\n");
    dir.write("docs/readme.md", "hello\n");

    let args = vec![
        "bsloc".to_string(),
        dir.path().to_string_lossy().to_string(),
        "--include".to_string(),
        "src/**".to_string(),
        "--include-category".to_string(),
        "source".to_string(),
    ];

    let result = run_args(&args);
    assert_eq!(result.report.counts.scanned_files, 1);
    assert_eq!(result.report.by_category.len(), 1);
    assert_eq!(result.report.by_category[0].key, "source");
}

#[test]
fn reads_config_and_applies_flag_precedence() {
    let dir = TestDir::new();
    dir.write(".bsloc.toml", "json = true\ninclude = [\"src/**\"]\n");
    dir.write("src/main.rs", "fn main() {}\n");
    dir.write("tests/test_main.rs", "fn test_it() {}\n");

    let root = dir.path().to_string_lossy().to_string();

    let config_only = vec!["bsloc".to_string(), root.clone()];
    let result = run_args(&config_only);
    assert!(result.output.starts_with('{'));
    assert_eq!(result.report.counts.scanned_files, 1);

    let override_include = vec![
        "bsloc".to_string(),
        root,
        "--include".to_string(),
        "tests/**".to_string(),
    ];
    let result = run_args(&override_include);
    assert_eq!(result.report.counts.scanned_files, 1);
    assert_eq!(result.report.by_category[0].key, "test");
}

#[test]
fn files_flag_controls_per_file_details() {
    let dir = TestDir::new();
    dir.write("src/main.rs", "fn main() {}\n");

    let base_args = vec![
        "bsloc".to_string(),
        dir.path().to_string_lossy().to_string(),
        "--json".to_string(),
    ];
    let result = run_args(&base_args);
    assert!(result.report.files.is_none());

    let with_files = vec![
        "bsloc".to_string(),
        dir.path().to_string_lossy().to_string(),
        "--json".to_string(),
        "--files".to_string(),
    ];
    let result = run_args(&with_files);
    assert_eq!(result.report.files.as_ref().map(|v| v.len()), Some(1));
}

#[cfg(unix)]
#[test]
fn symlink_traversal_is_opt_in() {
    use std::os::unix::fs::symlink;

    let dir = TestDir::new();
    dir.write("real/main.rs", "fn main() {}\n");
    symlink(dir.path().join("real/main.rs"), dir.path().join("alias.rs")).expect("create symlink");

    let without_follow = vec![
        "bsloc".to_string(),
        dir.path().join("alias.rs").to_string_lossy().to_string(),
    ];
    let result = run_args(&without_follow);
    assert_eq!(result.report.counts.scanned_files, 0);

    let with_follow = vec![
        "bsloc".to_string(),
        dir.path().join("alias.rs").to_string_lossy().to_string(),
        "--follow-symlinks".to_string(),
    ];
    let result = run_args(&with_follow);
    assert_eq!(result.report.counts.scanned_files, 1);
}
