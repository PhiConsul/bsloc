# bsloc

`bsloc` is a cross-platform Rust CLI for counting source lines of code (SLOC) for files and directories.

It reports detailed line buckets:
- `code`
- `blank`
- `line_comment`
- `block_comment`
- `doc_comment`
- `mixed`
- `total`

## Features

- Scan a single file or one or more directories/files.
- Recursive directory traversal by default.
- Sensible default exclusions for common noise (for example: `.git`, `target`, `node_modules`, hidden files/dirs).
- Category and glob filtering.
- Optional project config via `.bsloc.toml`.
- Human-readable table output by default.
- Pretty JSON output via `--json`.

## Build

```bash
cargo build --release
```

Run from the workspace:

```bash
cargo run -- [OPTIONS] [PATHS]...
```

Or run the built binary:

```bash
./target/release/bsloc [OPTIONS] [PATHS]...
```

## Usage

```bash
bsloc [OPTIONS] [PATHS]...
```

If no path is provided, `.` is used.

## Quick Start

Count your current project:

```bash
bsloc .
```

Example text output:

```text
bsloc report
Paths: .
Scanned files: 13
Skipped files: 1

Totals:
code=1802 blank=287 line_comment=2 block_comment=0 doc_comment=11 mixed=16 total=2118

By Category:
key      files  code  blank  line  block  doc  mixed  total
-------  -----  ----  -----  ----  -----  ---  -----  -----
source      10  1257    209     2      0   11     12   1491
unknown      1   368     47     0      0    0      0    415
test         1   165     30     0      0    0      4    199
config       1    12      1     0      0    0      0     13
```

Get machine-readable output:

```bash
bsloc --json .
```

Example JSON output (truncated):

```json
{
  "meta": {
    "paths": ["."],
    "scanned_at_unix": 1772837375
  },
  "counts": {
    "scanned_files": 13,
    "skipped_files": 1
  },
  "totals": {
    "code": 1802,
    "blank": 287,
    "line_comment": 2,
    "block_comment": 0,
    "doc_comment": 11,
    "mixed": 16,
    "total": 2118
  }
}
```

### Common examples

Count one file:

```bash
bsloc src/main.rs
```

Count a directory recursively:

```bash
bsloc .
```

Scan multiple roots:

```bash
bsloc src tests docs
```

Emit pretty JSON:

```bash
bsloc --json .
```

Include per-file rows in output:

```bash
bsloc --files .
```

Filter by glob:

```bash
bsloc --include 'src/**' --exclude 'src/generated/**' .
```

Filter by category:

```bash
bsloc --include-category source --exclude-category docs .
```

Follow symlinks:

```bash
bsloc --follow-symlinks .
```

Disable built-in exclusions:

```bash
bsloc --no-default-excludes .
```

## Categories

Allowed category values:

- `source`
- `test`
- `docs`
- `build`
- `config`
- `scripts`
- `generated`
- `unknown`

## Configuration (`.bsloc.toml`)

By default, `bsloc` looks for `.bsloc.toml` in the scan root.

You can override with:
- `--config <PATH>` to use an explicit file.
- `--no-config` to disable config loading.

Example:

```toml
include = ["src/**"]
exclude = ["target/**", ".git/**"]
include_categories = ["source", "test"]
exclude_categories = ["docs"]
follow_symlinks = false
no_default_excludes = false
files = false
json = false
```

### Precedence

Settings precedence is:
1. CLI flags
2. Config file
3. Built-in defaults

For list fields (`include`, `exclude`, `include_categories`, `exclude_categories`):
- If a corresponding CLI flag is provided at least once, it replaces the config list.

## Output

### Text (default)

Text output includes:
- Header (paths, scanned files, skipped files)
- Totals line
- `By Category` table
- `By Language` table
- Optional `By File` table when `--files` is set

### JSON (`--json`)

JSON output includes:
- `meta` (paths, timestamp, settings snapshot)
- `counts` (`scanned_files`, `skipped_files`)
- `totals`
- `by_category`
- `by_language`
- optional `files` when `--files` is set

## Notes

- This is a heuristic line classifier, not a full parser.
- String-literal/comment edge cases may not be perfect.
- Binary files are skipped.
