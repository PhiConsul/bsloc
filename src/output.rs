use std::fmt::Write;

use crate::model::{FileReport, GroupReport, LineBuckets, ScanReport};

pub fn render_text(report: &ScanReport) -> String {
    let mut out = String::new();

    let joined_paths = report.meta.paths.join(", ");
    let _ = writeln!(out, "bsloc report");
    let _ = writeln!(out, "Paths: {}", joined_paths);
    let _ = writeln!(out, "Scanned files: {}", report.counts.scanned_files);
    let _ = writeln!(out, "Skipped files: {}", report.counts.skipped_files);
    let _ = writeln!(out);

    let _ = writeln!(out, "Totals:");
    out.push_str(&render_totals_line(report.totals));
    let _ = writeln!(out);

    let _ = writeln!(out, "By Category:");
    out.push_str(&render_group_table(&report.by_category));
    let _ = writeln!(out);

    let _ = writeln!(out, "By Language:");
    out.push_str(&render_group_table(&report.by_language));

    if let Some(files) = &report.files {
        let _ = writeln!(out);
        let _ = writeln!(out, "By File:");
        out.push_str(&render_file_table(files));
    }

    out
}

fn render_totals_line(buckets: LineBuckets) -> String {
    format!(
        "code={} blank={} line_comment={} block_comment={} doc_comment={} mixed={} total={}\n",
        buckets.code,
        buckets.blank,
        buckets.line_comment,
        buckets.block_comment,
        buckets.doc_comment,
        buckets.mixed,
        buckets.total
    )
}

fn render_group_table(groups: &[GroupReport]) -> String {
    let headers = [
        "key", "files", "code", "blank", "line", "block", "doc", "mixed", "total",
    ];

    let rows: Vec<Vec<String>> = groups
        .iter()
        .map(|group| {
            vec![
                group.key.clone(),
                group.files.to_string(),
                group.buckets.code.to_string(),
                group.buckets.blank.to_string(),
                group.buckets.line_comment.to_string(),
                group.buckets.block_comment.to_string(),
                group.buckets.doc_comment.to_string(),
                group.buckets.mixed.to_string(),
                group.buckets.total.to_string(),
            ]
        })
        .collect();

    render_table(&headers, &rows)
}

fn render_file_table(files: &[FileReport]) -> String {
    let headers = [
        "path", "language", "category", "code", "blank", "line", "block", "doc", "mixed", "total",
    ];

    let rows: Vec<Vec<String>> = files
        .iter()
        .map(|file| {
            vec![
                file.path.clone(),
                file.language.clone(),
                file.category.to_string(),
                file.buckets.code.to_string(),
                file.buckets.blank.to_string(),
                file.buckets.line_comment.to_string(),
                file.buckets.block_comment.to_string(),
                file.buckets.doc_comment.to_string(),
                file.buckets.mixed.to_string(),
                file.buckets.total.to_string(),
            ]
        })
        .collect();

    render_table(&headers, &rows)
}

fn render_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = headers.iter().map(|header| header.len()).collect();
    for row in rows {
        for (idx, cell) in row.iter().enumerate() {
            if cell.len() > widths[idx] {
                widths[idx] = cell.len();
            }
        }
    }

    let mut out = String::new();

    let _ = writeln!(
        out,
        "{}",
        render_line(headers.iter().map(|s| s.to_string()).collect(), &widths)
    );
    let separator: Vec<String> = widths.iter().map(|width| "-".repeat(*width)).collect();
    let _ = writeln!(out, "{}", render_line(separator, &widths));

    for row in rows {
        let _ = writeln!(out, "{}", render_line(row.to_vec(), &widths));
    }

    out
}

fn render_line(cells: Vec<String>, widths: &[usize]) -> String {
    let mut line = String::new();
    for (idx, cell) in cells.into_iter().enumerate() {
        if idx > 0 {
            line.push_str("  ");
        }

        let width = widths[idx];
        if idx == 0 {
            let _ = write!(line, "{cell:<width$}");
        } else {
            let _ = write!(line, "{cell:>width$}");
        }
    }
    line
}
