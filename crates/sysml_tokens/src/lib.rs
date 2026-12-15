//! Semantic tokenization for SysML: classifies tokens so editors can apply
//! semantic highlighting (keyword, string, number, comment, operator, variable, type,
//! namespace, class, interface, property, function).
//!
//! AST-driven ranges override lexer heuristics when a parse succeeds.

mod ast_ranges;
mod lexer;
mod types;

pub use ast_ranges::{ast_semantic_ranges, SourceRange};
pub use types::*;

use lexer::tokenize_line;

/// Flat LSP semantic token payload: five `u32` values per token
/// (deltaLine, deltaStart, length, tokenType, tokenModifiers).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SemanticTokensDto {
    pub data: Vec<u32>,
}

/// Legend token type names (indices 0..=11). Order must match the TYPE_* constants.
pub fn legend_token_types() -> &'static [&'static str] {
    &[
        "keyword",
        "string",
        "number",
        "comment",
        "operator",
        "variable",
        "type",
        "namespace",
        "class",
        "interface",
        "property",
        "function",
    ]
}

/// The AST ranges covering one line, maintained by sweeping lines in ascending order.
///
/// `candidates` yields range indices in ascending order, so callers that keep the first of
/// equally good matches see the same winner as a scan over every range.
struct LineSweep<'a> {
    ranges: &'a [(SourceRange, u32)],
    by_start_line: Vec<usize>,
    next: usize,
    line: Option<u32>,
    active: Vec<usize>,
}

impl<'a> LineSweep<'a> {
    fn new(ranges: &'a [(SourceRange, u32)]) -> Self {
        let mut by_start_line: Vec<usize> = (0..ranges.len()).collect();
        by_start_line.sort_by_key(|&index| ranges[index].0.start_line);
        Self {
            ranges,
            by_start_line,
            next: 0,
            line: None,
            active: Vec::new(),
        }
    }

    fn candidates(&mut self, line: u32) -> &[usize] {
        if self.line == Some(line) {
            return &self.active;
        }
        if self.line.is_some_and(|previous| line < previous) {
            self.next = 0;
            self.active.clear();
        }
        let mut added = false;
        while let Some(&index) = self.by_start_line.get(self.next) {
            if self.ranges[index].0.start_line > line {
                break;
            }
            self.active.push(index);
            self.next += 1;
            added = true;
        }
        let ranges = self.ranges;
        self.active
            .retain(|&index| ranges[index].0.end_line >= line);
        if added {
            self.active.sort_unstable();
        }
        self.line = Some(line);
        &self.active
    }
}

fn token_ast_type(
    line: u32,
    start_char: u32,
    length: u32,
    ast_ranges: &[(SourceRange, u32)],
    candidates: &[usize],
) -> Option<(u32, usize)> {
    let end_char = start_char + length;
    let mut best: Option<(u32, usize, u32)> = None;
    for &i in candidates {
        let (r, token_type) = &ast_ranges[i];
        if line >= r.start_line && line <= r.end_line {
            let range_start = if line == r.start_line {
                r.start_character
            } else {
                0
            };
            let range_end = if line == r.end_line {
                r.end_character
            } else {
                u32::MAX
            };
            if start_char >= range_start && end_char <= range_end {
                let span_len = range_end.saturating_sub(range_start);
                let replace = best.is_none_or(|(_, _, len)| span_len < len);
                if replace {
                    best = Some((*token_type, i, span_len));
                }
            }
        }
    }
    best.map(|(ty, idx, _)| (ty, idx))
}

/// Whether `range` covers exactly the token at `line`/`start` of `len` characters.
fn range_is_token(range: &SourceRange, line: u32, start: u32, len: u32) -> bool {
    range.start_line == line
        && range.end_line == line
        && range.start_character == start
        && range.end_character == start + len
}

fn apply_ast_semantic_ranges(
    tokens: &mut [(u32, u32, u32, u32)],
    ast_ranges: &[(SourceRange, u32)],
    lines: &[&str],
    window: Option<(u32, u32)>,
    mut log_out: Option<&mut Vec<String>>,
) {
    // Lexer tokens use scalar indices internally; the public syntax contract uses UTF-16.
    let scalar_column = |line: u32, column: u32| {
        let text = *lines.get(line as usize)?;
        let mut units = 0;
        for (index, character) in text.chars().enumerate() {
            if units == column {
                return Some(index as u32);
            }
            units += character.len_utf16() as u32;
        }
        (units == column).then_some(text.chars().count() as u32)
    };
    let mut scalar_ranges = Vec::new();
    let mut original_indices = Vec::new();
    for (orig_idx, (range, kind)) in ast_ranges.iter().enumerate() {
        if let Some((win_start, win_end)) = window {
            if range.start_line > win_end || range.end_line < win_start {
                continue;
            }
        }
        let (Some(start_character), Some(end_character)) = (
            scalar_column(range.start_line, range.start_character),
            scalar_column(range.end_line, range.end_character),
        ) else {
            continue;
        };
        scalar_ranges.push((
            SourceRange {
                start_line: range.start_line,
                start_character,
                end_line: range.end_line,
                end_character,
            },
            *kind,
        ));
        original_indices.push(orig_idx);
    }
    let total_ranges = ast_ranges.len();
    let ast_ranges = scalar_ranges.as_slice();
    if let Some(log) = log_out.as_mut() {
        if !ast_ranges.is_empty() {
            if window.is_some() {
                log.push(format!(
                    "[SYSML semantic tokens] AST ranges ({} in window of {} total, first 20):",
                    ast_ranges.len(),
                    total_ranges
                ));
            } else {
                log.push(format!(
                    "[SYSML semantic tokens] AST ranges ({} total, first 20):",
                    ast_ranges.len()
                ));
            }
            for (i, (r, ty)) in ast_ranges.iter().enumerate().take(20) {
                let text: String = lines
                    .get(r.start_line as usize)
                    .map(|l| {
                        l.chars()
                            .skip(r.start_character as usize)
                            .take((r.end_character.saturating_sub(r.start_character)) as usize)
                            .collect::<String>()
                    })
                    .unwrap_or_default()
                    .replace('\n', "\\n");
                log.push(format!(
                    "  #{} {}:{}..{} {} \"{}\"",
                    original_indices[i],
                    r.start_line,
                    r.start_character,
                    r.end_character,
                    TYPE_NAMES[*ty as usize],
                    text
                ));
            }
            if ast_ranges.len() > 20 {
                log.push(format!("  ... and {} more", ast_ranges.len() - 20));
            }
        }
    }
    let mut sweep = LineSweep::new(ast_ranges);
    for (line, start, len, type_idx) in tokens.iter_mut() {
        let can_override = *type_idx == TYPE_VARIABLE
            || *type_idx == TYPE_NAMESPACE
            || *type_idx == TYPE_KEYWORD
            || *type_idx == TYPE_TYPE;
        if can_override {
            let candidates = sweep.candidates(*line);
            if let Some((ast_type, range_idx)) =
                token_ast_type(*line, *start, *len, ast_ranges, candidates)
            {
                if *type_idx == TYPE_TYPE && ast_type == TYPE_PROPERTY {
                    continue;
                }
                // Reserved-keyword text (e.g. `entry`, `standard`, `concern`) can also be a
                // legal identifier (enum member, attribute name) elsewhere in the grammar.
                // The lexer classifies purely by spelling, so only let the AST's precisely
                // spanned identifier classification override it -- not looser AST guesses,
                // and not a range that merely contains the keyword (`in` before a parameter
                // name, `as` inside a value expression).
                if *type_idx == TYPE_KEYWORD
                    && ast_type != TYPE_KEYWORD
                    && (ast_type != TYPE_PROPERTY
                        || !range_is_token(&ast_ranges[range_idx].0, *line, *start, *len))
                {
                    continue;
                }
                if let Some(log) = log_out.as_mut() {
                    let token_text: String = lines
                        .get(*line as usize)
                        .map(|l| {
                            l.chars()
                                .skip(*start as usize)
                                .take(*len as usize)
                                .collect::<String>()
                        })
                        .unwrap_or_default();
                    let (r, _) = &ast_ranges[range_idx];
                    log.push(format!(
                        "[SYSML semantic tokens] OVERRIDE token \"{}\" at {}:{} len {}: {} -> {} (matched AST range #{}: {}:{}..{} {})",
                        token_text.replace('\n', "\\n"),
                        line,
                        start,
                        len,
                        TYPE_NAMES[*type_idx as usize],
                        TYPE_NAMES[ast_type as usize],
                        original_indices[range_idx],
                        r.start_line,
                        r.start_character,
                        r.end_character,
                        TYPE_NAMES[ast_type as usize]
                    ));
                }
                *type_idx = ast_type;
            }
        }
    }
}

fn to_utf16_units(lines: &[&str], line: u32, start_char: u32, length: u32) -> (u32, u32) {
    let line_str = lines.get(line as usize).unwrap_or(&"");
    let mut start_utf16 = 0u32;
    let mut len_utf16 = 0u32;
    for (i, c) in line_str.chars().enumerate() {
        let u16 = c.len_utf16() as u32;
        if i < start_char as usize {
            start_utf16 += u16;
        } else if i < (start_char + length) as usize {
            len_utf16 += u16;
        } else {
            break;
        }
    }
    (start_utf16, len_utf16)
}

fn encode_flat(tokens: &[(u32, u32, u32, u32)], lines: &[&str]) -> Vec<u32> {
    let mut data = Vec::with_capacity(tokens.len() * 5);
    let mut prev_line = 0u32;
    let mut prev_start_utf16 = 0u32;

    for &(line, start_char, length, token_type) in tokens {
        let (start_utf16, len_utf16) = to_utf16_units(lines, line, start_char, length);
        let delta_line = line - prev_line;
        let delta_start = if line == prev_line {
            start_utf16.saturating_sub(prev_start_utf16)
        } else {
            start_utf16
        };
        data.push(delta_line);
        data.push(delta_start);
        data.push(len_utf16);
        data.push(token_type);
        data.push(0);
        prev_line = line;
        prev_start_utf16 = start_utf16;
    }

    data
}

/// Produce semantic tokens for the full document.
pub fn semantic_tokens_full(
    text: &str,
    ast_ranges: Option<&[(SourceRange, u32)]>,
) -> (SemanticTokensDto, Vec<String>) {
    semantic_tokens_full_debug(text, ast_ranges, false)
}

/// Produce semantic tokens for the full document, optionally tracing AST merges.
pub fn semantic_tokens_full_debug(
    text: &str,
    ast_ranges: Option<&[(SourceRange, u32)]>,
    debug: bool,
) -> (SemanticTokensDto, Vec<String>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut all_tokens = Vec::new();
    let mut in_block_comment = false;
    for (line_index, line) in lines.iter().enumerate() {
        let (line_tokens, still_in) = tokenize_line(line, line_index as u32, in_block_comment);
        in_block_comment = still_in;
        all_tokens.extend(line_tokens);
    }
    let mut log_lines = Vec::new();
    if let Some(ranges) = ast_ranges {
        let log_out = debug.then_some(&mut log_lines);
        apply_ast_semantic_ranges(&mut all_tokens, ranges, &lines, None, log_out);
    }
    (
        SemanticTokensDto {
            data: encode_flat(&all_tokens, &lines),
        },
        log_lines,
    )
}

/// Parse text and return Spec42 semantic tokens with AST refinement.
///
/// Hosts (LSP, Babel42, WASM) should call this instead of depending on
/// `sysml-v2-parser` directly. Uses a partial/editor parse when possible so
/// highlighting still works on incomplete documents; falls back to lexer-only
/// classification when the AST contributes no ranges.
#[must_use]
pub fn semantic_tokens_for_text(text: &str) -> SemanticTokensDto {
    let parsed = sysml_query::syntax::SyntaxService::new().parse_text(text);
    let ranges = ast_semantic_ranges(&parsed, text);
    let (dto, _) = if ranges.is_empty() {
        semantic_tokens_full(text, None)
    } else {
        semantic_tokens_full(text, Some(&ranges))
    };
    dto
}

fn block_comment_state_after_line(lines: &[&str], through_line: u32) -> bool {
    let mut in_block = false;
    for (line_index, line) in lines.iter().take(through_line as usize + 1).enumerate() {
        let (_, still_in) = tokenize_line(line, line_index as u32, in_block);
        in_block = still_in;
    }
    in_block
}

/// Produce semantic tokens overlapping the given range.
pub fn semantic_tokens_range(
    text: &str,
    start_line: u32,
    start_character: u32,
    end_line: u32,
    end_character: u32,
    ast_ranges: Option<&[(SourceRange, u32)]>,
) -> (SemanticTokensDto, Vec<String>) {
    semantic_tokens_range_debug(
        text,
        start_line,
        start_character,
        end_line,
        end_character,
        ast_ranges,
        false,
    )
}

/// Produce semantic tokens overlapping the given range, optionally tracing AST merges.
pub fn semantic_tokens_range_debug(
    text: &str,
    start_line: u32,
    start_character: u32,
    end_line: u32,
    end_character: u32,
    ast_ranges: Option<&[(SourceRange, u32)]>,
    debug: bool,
) -> (SemanticTokensDto, Vec<String>) {
    let mut all_tokens = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let max_line = lines.len().saturating_sub(1) as u32;
    let line_end = end_line.min(max_line);

    let mut in_block_comment = if start_line > 0 {
        block_comment_state_after_line(&lines, start_line - 1)
    } else {
        false
    };

    for line_index in start_line..=line_end {
        let line = lines.get(line_index as usize).unwrap_or(&"");
        let (line_tokens, still_in) = tokenize_line(line, line_index, in_block_comment);
        in_block_comment = still_in;

        for (ln, start_char, length, token_type) in line_tokens {
            let (start_utf16, length_utf16) = to_utf16_units(&lines, ln, start_char, length);
            let token_end_char = start_utf16 + length_utf16;
            let range_start_char = if ln == start_line { start_character } else { 0 };
            let range_end_char = if ln == end_line {
                end_character
            } else {
                u32::MAX
            };
            if token_end_char <= range_start_char || start_utf16 >= range_end_char {
                continue;
            }
            all_tokens.push((ln, start_char, length, token_type));
        }
    }

    let mut log_lines = Vec::new();
    if let Some(ranges) = ast_ranges {
        let log_out = debug.then_some(&mut log_lines);
        apply_ast_semantic_ranges(
            &mut all_tokens,
            ranges,
            &lines,
            Some((start_line, line_end)),
            log_out,
        );
    }

    (
        SemanticTokensDto {
            data: encode_flat(&all_tokens, &lines),
        },
        log_lines,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_ast_ranges_and_range_requests_agree_after_an_emoji() {
        let text = "package P { /* é😀 */ part def Motor; }";
        let start = text[..text.find("Motor").unwrap()].encode_utf16().count() as u32;
        let parsed = sysml_query::syntax::SyntaxService::new().parse_text(text);
        let ranges = ast_semantic_ranges(&parsed, text);
        let full = semantic_tokens_for_text(text);
        let mut column = 0;
        let mut found = false;
        for token in full.data.as_chunks::<5>().0 {
            column += token[1];
            if column == start {
                assert_eq!((token[2], token[3]), (5, TYPE_CLASS));
                found = true;
            }
        }
        assert!(found);
        let (range, _) = semantic_tokens_range(text, 0, start, 0, start + 5, Some(&ranges));
        assert_eq!(range.data, vec![0, start, 5, TYPE_CLASS, 0]);
    }

    #[test]
    fn test_utf16_conversion_ascii() {
        let lines = &["\tin panAngle : Real;"];
        let (start, len) = to_utf16_units(lines, 0, 4, 8);
        assert_eq!((start, len), (4, 8), "panAngle at char 4, len 8");
    }

    #[test]
    fn test_utf16_conversion_non_bmp() {
        let lines = &["in pan\u{1F44D}gle : Real;"];
        let (start, len) = to_utf16_units(lines, 0, 4, 7);
        assert_eq!((start, len), (4, 8), "pan👋gle: p at 4, 7 chars = 8 UTF-16");
    }

    #[test]
    fn test_position_is_not_a_keyword() {
        let line = "\tout position : String;";
        let (tokens, _still_in_comment) = tokenize_line(line, 0, false);

        let mut saw_position = false;
        for (ln, start, len, ty) in tokens {
            assert_eq!(ln, 0);
            if &line[start as usize..(start + len) as usize] == "position" {
                saw_position = true;
                assert_eq!(ty, TYPE_VARIABLE);
            }
        }
        assert!(saw_position, "expected to tokenize 'position'");
    }

    #[test]
    fn line_sweep_candidates_match_a_full_scan_in_either_direction() {
        // Deterministic overlapping, nested, and multi-line ranges.
        let mut seed = 0x9e37_79b9_u32;
        let mut next = move |bound: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % bound
        };
        let ranges: Vec<(SourceRange, u32)> = (0..200)
            .map(|index| {
                let start_line = next(40);
                let end_line = start_line + next(6);
                let start_character = next(30);
                let end_character = if end_line == start_line {
                    start_character + 1 + next(20)
                } else {
                    next(30)
                };
                (
                    SourceRange {
                        start_line,
                        start_character,
                        end_line,
                        end_character,
                    },
                    index % 7,
                )
            })
            .collect();
        let all: Vec<usize> = (0..ranges.len()).collect();
        // Ascending sweep, then a descending sweep that forces the sweep to reset.
        let lines: Vec<u32> = (0..50).chain((0..50).rev()).collect();
        let mut sweep = LineSweep::new(&ranges);
        for line in lines {
            for start in 0..35 {
                for length in 1..4 {
                    let expected = token_ast_type(line, start, length, &ranges, &all);
                    let actual =
                        token_ast_type(line, start, length, &ranges, sweep.candidates(line));
                    assert_eq!(actual, expected, "line {line}, token {start}+{length}");
                }
            }
        }
    }

    #[test]
    fn flat_encoding_is_multiple_of_five() {
        let text = "package P { part def Robot; }";
        let (tokens, _) = semantic_tokens_full(text, None);
        assert!(!tokens.data.is_empty());
        assert_eq!(tokens.data.len() % 5, 0);
    }

    #[test]
    fn semantic_tokens_for_text_applies_ast_ranges() {
        let text = "package Demo {\n  part def Vehicle;\n}\n";
        let tokens = semantic_tokens_for_text(text);
        assert!(!tokens.data.is_empty());
        assert_eq!(tokens.data.len() % 5, 0);
        // AST path should classify declaration names beyond bare lexer keywords.
        let lexer_only = semantic_tokens_full(text, None).0;
        assert_ne!(
            tokens.data, lexer_only.data,
            "AST refinement should change token classification for part def names"
        );
    }

    #[test]
    fn debug_logging_is_empty_when_disabled_and_populated_when_enabled() {
        let text = "package Demo {\n  part def Vehicle;\n}\n";
        let parsed = sysml_query::syntax::SyntaxService::new().parse_text(text);
        let ranges = ast_semantic_ranges(&parsed, text);
        let (_, off) = semantic_tokens_full_debug(text, Some(&ranges), false);
        let (_, on) = semantic_tokens_full_debug(text, Some(&ranges), true);
        assert!(
            off.is_empty(),
            "debug traces stay empty unless explicitly requested"
        );
        assert!(
            on.iter()
                .any(|line| line.contains("[SYSML semantic tokens]")),
            "enabled debug logging should record AST ranges or overrides: {on:?}"
        );
    }

    #[test]
    fn range_window_filter_matches_unfiltered_ast_ranges_across_multiline_spans() {
        let text = concat!(
            "package Demo {\n",
            "  part def Alpha {\n",
            "    attribute mass : Real;\n",
            "    part wheel : Wheel;\n",
            "  }\n",
            "  part def Beta {\n",
            "    attribute speed : Real;\n",
            "  }\n",
            "}\n",
        );
        let parsed = sysml_query::syntax::SyntaxService::new().parse_text(text);
        let mut ranges = ast_semantic_ranges(&parsed, text);
        // Add multi-line ranges that straddle, enclose, or end inside candidate windows.
        ranges.push((
            SourceRange {
                start_line: 1,
                start_character: 2,
                end_line: 4,
                end_character: 3,
            },
            TYPE_TYPE,
        ));
        ranges.push((
            SourceRange {
                start_line: 2,
                start_character: 4,
                end_line: 6,
                end_character: 26,
            },
            TYPE_PROPERTY,
        ));

        let lines: Vec<&str> = text.lines().collect();
        let windows = [
            (0, 0, 1, 18),
            (2, 0, 2, 26),
            (2, 4, 3, 23),
            (3, 0, 5, 17),
            (5, 0, 7, 3),
            (0, 0, 8, 1),
        ];
        for (start_line, start_char, end_line, end_char) in windows {
            let (filtered, _) = semantic_tokens_range_debug(
                text,
                start_line,
                start_char,
                end_line,
                end_char,
                Some(&ranges),
                false,
            );
            // Reference path: tokenize the same window and apply all AST ranges without window filtering.
            let mut ref_tokens = Vec::new();
            let max_line = lines.len().saturating_sub(1) as u32;
            let line_end = end_line.min(max_line);
            let mut in_block = if start_line > 0 {
                block_comment_state_after_line(&lines, start_line - 1)
            } else {
                false
            };
            for line_index in start_line..=line_end {
                let (line_tokens, still_in) =
                    tokenize_line(lines[line_index as usize], line_index, in_block);
                in_block = still_in;
                for (ln, sc, len, ty) in line_tokens {
                    let (start_utf16, len_utf16) = to_utf16_units(&lines, ln, sc, len);
                    let token_end_char = start_utf16 + len_utf16;
                    let range_start_char = if ln == start_line { start_char } else { 0 };
                    let range_end_char = if ln == end_line { end_char } else { u32::MAX };
                    if token_end_char <= range_start_char || start_utf16 >= range_end_char {
                        continue;
                    }
                    ref_tokens.push((ln, sc, len, ty));
                }
            }
            apply_ast_semantic_ranges(&mut ref_tokens, &ranges, &lines, None, None);
            let unfiltered = encode_flat(&ref_tokens, &lines);
            assert_eq!(
                filtered.data, unfiltered,
                "window filter mismatch on ({start_line}:{start_char}..{end_line}:{end_char})"
            );
        }

        // Debug logs for a sub-window should report both the window count and document-wide indices.
        let (_, debug_logs) = semantic_tokens_range_debug(text, 5, 0, 7, 3, Some(&ranges), true);
        let expected_total = format!("of {} total", ranges.len());
        assert!(
            debug_logs.iter().any(|line| line.contains(&expected_total)),
            "expected window header with total count '{expected_total}': {debug_logs:?}"
        );
        let beta_idx = ranges
            .iter()
            .position(|(r, _)| r.start_line == 5 && r.end_line == 5)
            .expect("Beta range on line 5");
        let expected_idx = format!("#{beta_idx} ");
        assert!(
            debug_logs.iter().any(|line| line.contains(&expected_idx)),
            "expected document-wide index '{expected_idx}' in debug log: {debug_logs:?}"
        );
    }
}
