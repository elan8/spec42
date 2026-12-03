//! Where new source text goes, read from the syntax tree: shared by quick fixes and model edits
//! so that both place and indent a new member the same way.

use sysml_query::resolved_slice::{TextPosition, TextRange};
use sysml_query::syntax::SyntaxRange;

pub(crate) fn line(text: &str, line: u32) -> &str {
    text.lines().nth(line as usize).unwrap_or_default()
}

pub(crate) fn indent(text: &str, number: u32) -> &str {
    let line = line(text, number);
    &line[..line.len() - line.trim_start().len()]
}

/// The indentation of a member of `body`: that of its first non-blank line, or one level deeper
/// than the line that opens it.
pub(crate) fn member_indent(text: &str, body: &SyntaxRange) -> String {
    (body.start_line + 1..body.end_line)
        .find(|number| !line(text, *number).trim().is_empty())
        .map(|number| indent(text, number).to_string())
        .unwrap_or_else(|| format!("{}    ", indent(text, body.start_line)))
}

/// Where and how to write `statement` as the last member of the braced `body`: on its own line
/// before a `}` that closes its own line, else inline before the `}`.
pub(crate) fn last_member_insertion(
    text: &str,
    body: &SyntaxRange,
    statement: &str,
) -> Option<(TextPosition, String)> {
    let close = body.end_character.checked_sub(1)?;
    let closing = line(text, body.end_line);
    let offset = crate::text::position_to_byte_offset(closing, 0, close)?;
    if body.end_line > body.start_line && closing[..offset].chars().all(char::is_whitespace) {
        Some((
            TextPosition::new(body.end_line, 0),
            format!("{}{statement}\n", member_indent(text, body)),
        ))
    } else {
        Some((
            TextPosition::new(body.end_line, close),
            format!("{statement} "),
        ))
    }
}

/// How to give the `;`-form declaration at `declaration` a body holding `statement`: the range of
/// its closing `;` and the braced body that replaces it.
pub(crate) fn semicolon_body_insertion(
    text: &str,
    declaration: TextRange,
    statement: &str,
) -> Option<(TextRange, String)> {
    let close = TextPosition::new(
        declaration.end.line,
        declaration.end.character.checked_sub(1)?,
    );
    let last = line(text, declaration.end.line);
    let offset = crate::text::position_to_byte_offset(last, 0, close.character)?;
    (last.get(offset..offset + 1)? == ";").then_some(())?;
    let indent = indent(text, declaration.start.line);
    Some((
        TextRange::new(close, declaration.end),
        format!(" {{\n{indent}    {statement}\n{indent}}}"),
    ))
}
