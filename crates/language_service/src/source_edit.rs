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

/// Where and how to declare a definition that a reference on `line` needs: on its own line just
/// above the member of `namespace` (else of the document's `top_level` members) that holds the
/// reference, at that member's indentation, so the definition comes before its first use. When the
/// reference is in no member, above its own line. A member that starts on its package's own line
/// (`package P { part car : Vehicle; }`) leaves no line inside the package above it, so there the
/// definition goes before the package's closing brace.
pub(crate) fn above_holding_member(
    text: &str,
    namespace: Option<&sysml_query::syntax::SyntaxOutlineNode>,
    top_level: &[sysml_query::syntax::SyntaxOutlineNode],
    line: u32,
    declaration: &str,
) -> Option<(TextPosition, String)> {
    let members = namespace.map_or(top_level, |namespace| namespace.children.as_slice());
    let line = members
        .iter()
        .find(|member| member.range.start_line <= line && line <= member.range.end_line)
        .map_or(line, |member| member.range.start_line);
    match namespace {
        Some(namespace) if line <= namespace.range.start_line => {
            last_member_insertion(text, namespace.body_range.as_ref()?, declaration)
        }
        _ => Some((
            TextPosition::new(line, 0),
            format!("{}{declaration}\n", indent(text, line)),
        )),
    }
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
        let indent = member_indent(text, body);
        Some((
            TextPosition::new(body.end_line, 0),
            format!("{indent}{}\n", indented(statement, &indent)),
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
    let statement = indented(statement, &format!("{indent}    "));
    Some((
        TextRange::new(close, declaration.end),
        format!(" {{\n{indent}    {statement}\n{indent}}}"),
    ))
}

/// Where and how to write `statement` on its own line right after the declaration that ends at
/// `declaration`, at the indentation of the line that declaration starts on. Written right after
/// the declaration, on lines of its own, when more follows it on its last line.
pub(crate) fn after_declaration_insertion(
    text: &str,
    declaration: TextRange,
    statement: &str,
) -> (TextPosition, String) {
    let indent = indent(text, declaration.start.line).to_owned();
    let statement = indented(statement, &indent);
    let end_line = line(text, declaration.end.line);
    let rest = crate::text::position_to_byte_offset(end_line, 0, declaration.end.character)
        .map_or("", |offset| &end_line[offset..])
        .trim();
    if !rest.is_empty() && !rest.starts_with("//") {
        // More is written after the declaration on its line, such as the `}` of a namespace
        // declared on one line: the line after it may be outside that namespace.
        (declaration.end, format!("\n{indent}{statement}\n{indent}"))
    } else if (declaration.end.line as usize) + 1 < text.lines().count() || text.ends_with('\n') {
        (
            TextPosition::new(declaration.end.line + 1, 0),
            format!("{indent}{statement}\n"),
        )
    } else {
        // The declaration ends the document's last line.
        (
            crate::text::document_end(text),
            format!("\n{indent}{statement}"),
        )
    }
}

/// `statement` with each line after its first indented by `indent` as well.
fn indented(statement: &str, indent: &str) -> String {
    statement.replace('\n', &format!("\n{indent}"))
}
