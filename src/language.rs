use std::path::Path;

use crate::model::Category;

#[derive(Debug, Clone, Copy)]
pub struct LanguageSpec {
    pub line_tokens: &'static [&'static str],
    pub block: Option<(&'static str, &'static str)>,
    pub doc_tokens: &'static [&'static str],
}

#[derive(Debug, Clone, Copy)]
pub struct Detection {
    pub language: &'static str,
    pub spec: &'static LanguageSpec,
    pub base_category: Category,
}

static NO_COMMENTS: LanguageSpec = LanguageSpec {
    line_tokens: &[],
    block: None,
    doc_tokens: &[],
};

static C_LIKE: LanguageSpec = LanguageSpec {
    line_tokens: &["//"],
    block: Some(("/*", "*/")),
    doc_tokens: &["///", "//!", "/**", "/*!"],
};

static HASH_COMMENTS: LanguageSpec = LanguageSpec {
    line_tokens: &["#"],
    block: None,
    doc_tokens: &[],
};

static SQL_COMMENTS: LanguageSpec = LanguageSpec {
    line_tokens: &["--"],
    block: Some(("/*", "*/")),
    doc_tokens: &[],
};

static HTML_COMMENTS: LanguageSpec = LanguageSpec {
    line_tokens: &[],
    block: Some(("<!--", "-->")),
    doc_tokens: &[],
};

static CSS_COMMENTS: LanguageSpec = LanguageSpec {
    line_tokens: &[],
    block: Some(("/*", "*/")),
    doc_tokens: &[],
};

pub fn detect(path: &Path) -> Detection {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match file_name.as_str() {
        "makefile" | "gnumakefile" => return d("Makefile", &HASH_COMMENTS, Category::Build),
        "cmakelists.txt" => return d("CMake", &HASH_COMMENTS, Category::Build),
        "dockerfile" => return d("Dockerfile", &HASH_COMMENTS, Category::Build),
        "justfile" => return d("Just", &HASH_COMMENTS, Category::Build),
        "build" | "build.bazel" | "workspace" => {
            return d("Bazel", &HASH_COMMENTS, Category::Build);
        }
        "readme" | "readme.md" | "changelog.md" | "license" => {
            return d("Markdown", &NO_COMMENTS, Category::Docs);
        }
        _ => {}
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match ext.as_str() {
        "rs" => d("Rust", &C_LIKE, Category::Source),
        "c" | "h" | "cc" | "hh" | "cpp" | "hpp" | "cxx" | "hxx" | "java" | "js" | "jsx" | "ts"
        | "tsx" | "mjs" | "cjs" | "cs" | "kt" | "kts" | "swift" | "scala" | "dart" => {
            d("C-like", &C_LIKE, Category::Source)
        }
        "go" => d("Go", &C_LIKE, Category::Source),
        "py" => d("Python", &HASH_COMMENTS, Category::Source),
        "rb" => d("Ruby", &HASH_COMMENTS, Category::Source),
        "php" => d("PHP", &C_LIKE, Category::Source),
        "sh" | "bash" | "zsh" | "fish" => d("Shell", &HASH_COMMENTS, Category::Scripts),
        "ps1" => d("PowerShell", &HASH_COMMENTS, Category::Scripts),
        "cmd" | "bat" => d("Batch", &NO_COMMENTS, Category::Scripts),
        "sql" => d("SQL", &SQL_COMMENTS, Category::Source),
        "css" | "scss" | "less" => d("CSS", &CSS_COMMENTS, Category::Source),
        "html" | "htm" | "xml" | "svg" => d("HTML", &HTML_COMMENTS, Category::Source),
        "toml" => d("TOML", &HASH_COMMENTS, Category::Config),
        "yaml" | "yml" => d("YAML", &HASH_COMMENTS, Category::Config),
        "ini" | "cfg" | "conf" | "env" => d("Config", &HASH_COMMENTS, Category::Config),
        "json" | "jsonc" => d("JSON", &NO_COMMENTS, Category::Config),
        "properties" => d("Properties", &HASH_COMMENTS, Category::Config),
        "md" | "markdown" | "rst" | "adoc" | "txt" => d("Docs", &NO_COMMENTS, Category::Docs),
        "mk" | "cmake" | "gradle" | "bzl" | "bazel" => d("Build", &HASH_COMMENTS, Category::Build),
        _ => d("Unknown", &NO_COMMENTS, Category::Unknown),
    }
}

pub fn apply_category_overrides(path_normalized: &str, base: Category) -> Category {
    if is_generated_path(path_normalized) {
        return Category::Generated;
    }

    if is_test_path(path_normalized)
        && matches!(
            base,
            Category::Source | Category::Scripts | Category::Unknown
        )
    {
        return Category::Test;
    }

    if is_docs_path(path_normalized) && matches!(base, Category::Source | Category::Unknown) {
        return Category::Docs;
    }

    base
}

fn d(language: &'static str, spec: &'static LanguageSpec, base_category: Category) -> Detection {
    Detection {
        language,
        spec,
        base_category,
    }
}

fn is_generated_path(path: &str) -> bool {
    has_component(path, "generated")
        || has_component(path, "gen")
        || path.contains(".g.rs")
        || path.contains(".generated.")
}

fn is_test_path(path: &str) -> bool {
    has_component(path, "test")
        || has_component(path, "tests")
        || has_component(path, "__tests__")
        || has_component(path, "spec")
        || has_component(path, "specs")
        || path.contains("_test.")
        || path.contains(".test.")
        || path.contains("_spec.")
        || path.contains(".spec.")
}

fn is_docs_path(path: &str) -> bool {
    has_component(path, "docs") || has_component(path, "doc")
}

fn has_component(path: &str, needle: &str) -> bool {
    path.split('/')
        .any(|comp| comp.eq_ignore_ascii_case(needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_path_overrides_category() {
        let category = apply_category_overrides("src/generated/types.rs", Category::Source);
        assert_eq!(category, Category::Generated);
    }

    #[test]
    fn test_path_overrides_unknown_category() {
        let category = apply_category_overrides("foo/tests/input.txt", Category::Unknown);
        assert_eq!(category, Category::Test);
    }
}
