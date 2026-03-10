use crate::language::LanguageSpec;
use crate::model::LineBuckets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Code,
    Blank,
    LineComment,
    BlockComment,
    DocComment,
    Mixed,
}

#[derive(Debug, Default, Clone, Copy)]
struct ParserState {
    in_block: bool,
    block_is_doc: bool,
}

pub fn classify_content(content: &str, spec: &LanguageSpec) -> LineBuckets {
    let mut buckets = LineBuckets::default();
    let mut state = ParserState::default();

    for line in content.lines() {
        buckets.total += 1;
        match classify_line(line, spec, &mut state) {
            LineKind::Code => buckets.code += 1,
            LineKind::Blank => buckets.blank += 1,
            LineKind::LineComment => buckets.line_comment += 1,
            LineKind::BlockComment => buckets.block_comment += 1,
            LineKind::DocComment => buckets.doc_comment += 1,
            LineKind::Mixed => buckets.mixed += 1,
        }
    }

    buckets
}

fn classify_line(line: &str, spec: &LanguageSpec, state: &mut ParserState) -> LineKind {
    if line.trim().is_empty() {
        return LineKind::Blank;
    }

    let mut idx = 0usize;
    let mut has_code = false;
    let mut has_comment = false;
    let mut saw_doc = false;
    let mut saw_non_doc_block = false;
    let mut saw_non_doc_line = false;

    while idx < line.len() {
        if state.in_block {
            has_comment = true;
            if state.block_is_doc {
                saw_doc = true;
            } else {
                saw_non_doc_block = true;
            }

            if let Some((_, block_end)) = spec.block {
                if let Some(end_pos) = find_from(line, block_end, idx) {
                    idx = end_pos + block_end.len();
                    state.in_block = false;
                    state.block_is_doc = false;
                    continue;
                }
            }

            // Entire remainder is comment text.
            break;
        }

        idx = skip_whitespace(line, idx);
        if idx >= line.len() {
            break;
        }

        if let Some(doc_token) = longest_match(spec.doc_tokens, line, idx) {
            has_comment = true;
            saw_doc = true;

            if is_block_doc_token(doc_token, spec.block) {
                let (_, block_end) = spec
                    .block
                    .expect("doc block token implies block token exists");
                idx += doc_token.len();
                if let Some(end_pos) = find_from(line, block_end, idx) {
                    idx = end_pos + block_end.len();
                    continue;
                }

                state.in_block = true;
                state.block_is_doc = true;
                break;
            }

            // Line-style doc comment consumes remainder.
            break;
        }

        if let Some(line_token) = longest_match(spec.line_tokens, line, idx) {
            has_comment = true;
            if !spec.doc_tokens.contains(&line_token) {
                saw_non_doc_line = true;
            }
            break;
        }

        if let Some((block_start, block_end)) = spec.block {
            if line[idx..].starts_with(block_start) {
                has_comment = true;
                saw_non_doc_block = true;
                idx += block_start.len();
                if let Some(end_pos) = find_from(line, block_end, idx) {
                    idx = end_pos + block_end.len();
                    continue;
                }

                state.in_block = true;
                state.block_is_doc = false;
                break;
            }
        }

        let next_comment = find_next_comment_start(line, idx, spec).unwrap_or(line.len());
        if line[idx..next_comment]
            .chars()
            .any(|ch| !ch.is_whitespace())
        {
            has_code = true;
        }
        idx = next_comment;
    }

    if has_code && has_comment {
        return LineKind::Mixed;
    }

    if has_code {
        return LineKind::Code;
    }

    if saw_doc {
        return LineKind::DocComment;
    }

    if saw_non_doc_block {
        return LineKind::BlockComment;
    }

    if saw_non_doc_line || has_comment {
        return LineKind::LineComment;
    }

    LineKind::Blank
}

fn is_block_doc_token(token: &str, block: Option<(&str, &str)>) -> bool {
    if let Some((start, _)) = block {
        token == start
    } else {
        false
    }
}

fn longest_match<'a>(tokens: &'a [&'a str], line: &str, idx: usize) -> Option<&'a str> {
    let slice = &line[idx..];
    tokens
        .iter()
        .copied()
        .filter(|token| slice.starts_with(token))
        .max_by_key(|token| token.len())
}

fn find_from(line: &str, token: &str, idx: usize) -> Option<usize> {
    line[idx..].find(token).map(|pos| idx + pos)
}

fn find_next_comment_start(line: &str, idx: usize, spec: &LanguageSpec) -> Option<usize> {
    let mut next = usize::MAX;

    for token in spec.line_tokens {
        if let Some(pos) = find_from(line, token, idx) {
            if pos < next {
                next = pos;
            }
        }
    }

    for token in spec.doc_tokens {
        if let Some(pos) = find_from(line, token, idx) {
            if pos < next {
                next = pos;
            }
        }
    }

    if let Some((start, _)) = spec.block {
        if let Some(pos) = find_from(line, start, idx) {
            if pos < next {
                next = pos;
            }
        }
    }

    if next == usize::MAX { None } else { Some(next) }
}

fn skip_whitespace(line: &str, mut idx: usize) -> usize {
    while idx < line.len() {
        let ch = line[idx..].chars().next().expect("valid char boundary");
        if ch.is_whitespace() {
            idx += ch.len_utf8();
        } else {
            break;
        }
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{LanguageSpec, detect};

    #[test]
    fn classifies_common_rust_line_types() {
        let content = "fn main() {}\n\n// comment\n/* block\nstill block */\n/// docs\nlet x = 1; // trailing\n";
        let spec = detect(std::path::Path::new("file.rs")).spec;
        let buckets = classify_content(content, spec);

        assert_eq!(
            buckets,
            LineBuckets {
                code: 1,
                blank: 1,
                line_comment: 1,
                block_comment: 2,
                doc_comment: 1,
                mixed: 1,
                total: 7,
            }
        );
    }

    #[test]
    fn block_comment_ending_with_code_is_mixed() {
        let content = "/* comment\n*/ let x = 1;\n";
        let spec = detect(std::path::Path::new("file.c")).spec;
        let buckets = classify_content(content, spec);

        assert_eq!(buckets.block_comment, 1);
        assert_eq!(buckets.mixed, 1);
        assert_eq!(buckets.total, 2);
    }

    #[test]
    fn no_comment_language_treats_non_blank_as_code() {
        static SPEC: LanguageSpec = LanguageSpec {
            line_tokens: &[],
            block: None,
            doc_tokens: &[],
        };
        let content = "hello\n\nworld\n";
        let buckets = classify_content(content, &SPEC);

        assert_eq!(buckets.code, 2);
        assert_eq!(buckets.blank, 1);
        assert_eq!(buckets.total, 3);
    }
}
