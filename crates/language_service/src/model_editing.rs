//! Model edits requested from a view, materialized as text.
//!
//! What may change is a typed plan the published model answers (`edits().plan`); this module only
//! spells that plan in the source the model was published from. A document whose editor text has
//! moved past that source gets no edit, because the plan's positions address older text. Every
//! result is reparsed, and an edit that would leave the document with a syntax error is refused.

use std::borrow::Cow;
use std::collections::BTreeMap;

use sysml_query::resolved_slice::{
    EditPlan, EditTarget, NewMember, PublishedModel, SourceLocation, TextPosition, TextRange,
};
use url::Url;

use crate::dto::TextEditDto;
use crate::workspace::WorkspaceSnapshot;

/// A planned edit: the authored text it replaces, and the edits that apply a new value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEdit {
    /// The authored value as the modeller sees it, to prefill an editor.
    pub current: String,
    /// The document an editor for this edit is opened on.
    pub document: Url,
    /// Empty when no value was given or the value is unchanged.
    pub edits: Vec<TextEditDto>,
    /// The element an applied insertion declares, when it is named.
    pub created: Option<CreatedElement>,
}

/// A named element an edit declares: what a view looks for after the edit, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedElement {
    /// In the form view products carry (`Package::part`).
    pub qualified_name: String,
    pub document: Url,
    /// Where the new member's text starts.
    pub at: TextPosition,
}

/// Why a model edit was not produced, with a stable code and a message for the modeller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEditError {
    pub code: &'static str,
    pub message: Cow<'static, str>,
}

impl ModelEditError {
    fn new(code: &'static str, message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// The editor text or the publication changed after the view was produced.
    pub fn is_stale(&self) -> bool {
        self.code == STALE
    }

    fn stale() -> Self {
        Self::new(STALE, "The model changed. Refresh the view and try again.")
    }
}

const STALE: &str = "stale";

/// Plan `target` and, given `value`, spell the change in the published source.
pub fn model_edit(
    workspace: &impl WorkspaceSnapshot,
    target: EditTarget,
    value: Option<&str>,
) -> Result<ModelEdit, ModelEditError> {
    let model = workspace
        .published_model()
        .ok_or_else(ModelEditError::stale)?;
    edit_in(&Sources::new(workspace, model), target, value)
}

/// Which of `targets` can be edited: `model_edit` without a value for each. One check of each
/// document's text serves them all, and each distinct target is planned once: a view draws one
/// element at many occurrences, and whether it can be renamed, deleted or given a member does not
/// depend on which occurrence asks.
pub fn editable_targets(
    workspace: &impl WorkspaceSnapshot,
    targets: impl IntoIterator<Item = EditTarget>,
) -> Vec<bool> {
    let Some(model) = workspace.published_model() else {
        return targets.into_iter().map(|_| false).collect();
    };
    let sources = Sources::new(workspace, model);
    let mut planned = std::collections::HashMap::new();
    targets
        .into_iter()
        .map(|target| {
            *planned
                .entry(target.clone())
                .or_insert_with(|| edit_in(&sources, target, None).is_ok())
        })
        .collect()
}

fn edit_in<W: WorkspaceSnapshot>(
    sources: &Sources<'_, W>,
    target: EditTarget,
    value: Option<&str>,
) -> Result<ModelEdit, ModelEditError> {
    let plan = sources
        .model
        .edits()
        .plan(target.clone(), value)
        .map_err(|refusal| ModelEditError::new(refusal.code(), refusal.message(&target)))?;
    let mut created = None;
    let (anchor, current, replacements) = match plan {
        EditPlan::Rename {
            declaration,
            occurrences,
        } => {
            let current = sources.slice(declaration)?.to_owned();
            let replacements = value
                .map(|name| {
                    occurrences
                        .iter()
                        .map(|location| (*location, name.to_owned()))
                        .collect()
                })
                .unwrap_or_default();
            (declaration, current, replacements)
        }
        EditPlan::InsertMember {
            owner,
            member,
            created: created_name,
        } => {
            let parsed = sources.parsed(owner.document)?;
            let text = sources.text(owner.document)?;
            let declaration = parsed
                .declaration_starting_at(owner.range.start)
                .ok_or_else(|| {
                    ModelEditError::new("absent", "The owner's declaration is unavailable.")
                })?;
            let insertion = |statement: &str| {
                match declaration.body_range {
                    Some(body) => crate::source_edit::last_member_insertion(text, &body, statement)
                        .map(|(at, text)| (TextRange::new(at, at), text)),
                    None => {
                        crate::source_edit::semicolon_body_insertion(text, owner.range, statement)
                    }
                }
                .ok_or_else(|| {
                    ModelEditError::new(
                        "absent",
                        "The owner's body could not be located in the source.",
                    )
                })
            };
            // Without a value too, so a member is offered only where it can be placed.
            insertion("")?;
            let (replacements, declared) = insert(&member, value, |statement| {
                let (range, text) = insertion(statement)?;
                Ok((SourceLocation { range, ..owner }, text))
            })?;
            created = declared.and_then(|at| Some((created_name?, at)));
            (owner, default_name(&member), replacements)
        }
        EditPlan::InsertAfter {
            sibling,
            member,
            created: created_name,
        } => {
            let text = sources.text(sibling.document)?;
            let (replacements, declared) = insert(&member, value, |statement| {
                let (at, text) =
                    crate::source_edit::after_declaration_insertion(text, sibling.range, statement);
                Ok((
                    SourceLocation {
                        range: TextRange::new(at, at),
                        ..sibling
                    },
                    text,
                ))
            })?;
            created = declared.and_then(|at| Some((created_name?, at)));
            (sibling, default_name(&member), replacements)
        }
        EditPlan::DeleteDeclaration { declaration } => {
            let current = sources.slice(declaration)?.to_owned();
            let text = sources.text(declaration.document)?;
            let replacements = value
                .map(|_| {
                    (
                        SourceLocation {
                            range: deletion_range(text, declaration.range),
                            ..declaration
                        },
                        String::new(),
                    )
                })
                .into_iter()
                .collect();
            (declaration, current, replacements)
        }
        EditPlan::ShortName {
            declaration,
            name,
            authored,
            references,
        } => {
            let parsed = sources.parsed(declaration.document)?;
            let found = parsed.short_name_before(declaration.range.start, name.range.start);
            if found.is_some() != authored {
                return Err(ModelEditError::new(
                    "unavailable",
                    "The short name could not be located in the source.",
                ));
            }
            let at = |range| SourceLocation {
                range,
                ..declaration
            };
            let current = match found {
                Some((_, inner)) => sources.slice(at(inner))?.to_owned(),
                None => String::new(),
            };
            let replacements = match value.map(str::trim) {
                None => Vec::new(),
                Some(value) if value == current => Vec::new(),
                Some(value) => {
                    // References spelled with the old short name follow it.
                    if value.is_empty() && !references.is_empty() {
                        return Err(ModelEditError::new(
                            "referenced",
                            "References use this short name. Change them before removing it.",
                        ));
                    }
                    let mut replacements = references
                        .iter()
                        .map(|reference| (*reference, value.to_owned()))
                        .collect::<Vec<_>>();
                    replacements.push(match found {
                        // `<old> name` loses the whole `<old> ` prefix.
                        Some((delimited, _)) if value.is_empty() => (
                            at(TextRange::new(delimited.start, name.range.start)),
                            String::new(),
                        ),
                        Some((_, inner)) => (at(inner), value.to_owned()),
                        None => (
                            at(TextRange::new(name.range.start, name.range.start)),
                            format!("<{value}> "),
                        ),
                    });
                    replacements
                }
            };
            (declaration, current, replacements)
        }
        EditPlan::DocumentationBody { body } => {
            let authored = sources.slice(body)?;
            let current = documentation_text(authored);
            let replacements = value
                .map(|text| documentation_body(sources, body, authored, text))
                .transpose()?
                .into_iter()
                .map(|text| (body, text))
                .collect();
            (body, current, replacements)
        }
        EditPlan::Expression { expression } => {
            let current = sources.slice(expression)?.to_owned();
            let replacements = value
                .map(|text| {
                    let text = text.trim();
                    let language = sources.parsed(expression.document)?.language();
                    if !sysml_query::syntax::SyntaxService::new()
                        .is_single_expression(text, language)
                    {
                        return Err(ModelEditError::new(
                            "invalid-value",
                            "Enter one SysML expression, such as 42, true or 2 * span.",
                        ));
                    }
                    Ok((expression, text.to_owned()))
                })
                .transpose()?
                .into_iter()
                .collect();
            (expression, current, replacements)
        }
    };
    let document = sources.uri(anchor.document)?;
    let edits = sources.text_edits(replacements)?;
    let created = created.filter(|_| !edits.is_empty()).map(
        |(qualified_name, at): (Box<str>, TextPosition)| CreatedElement {
            qualified_name: qualified_name.into(),
            document: document.clone(),
            at,
        },
    );
    Ok(ModelEdit {
        current,
        document,
        edits,
        created,
    })
}

/// The published sources a plan addresses, checked against what the editor holds.
struct Sources<'w, W> {
    workspace: &'w W,
    model: &'w PublishedModel,
    /// Documents whose editor text was already found to be the published text.
    current:
        std::cell::RefCell<std::collections::BTreeSet<sysml_query::resolved_slice::DocumentId>>,
    /// The line starts of the documents a location was sought in.
    lines: std::cell::RefCell<
        BTreeMap<sysml_query::resolved_slice::DocumentId, std::rc::Rc<crate::text::LineStarts>>,
    >,
}

impl<'w, W: WorkspaceSnapshot> Sources<'w, W> {
    fn new(workspace: &'w W, model: &'w PublishedModel) -> Self {
        Self {
            workspace,
            model,
            current: Default::default(),
            lines: Default::default(),
        }
    }

    fn uri(
        &self,
        document: sysml_query::resolved_slice::DocumentId,
    ) -> Result<Url, ModelEditError> {
        let identity = self
            .model
            .document_identity(document)
            .ok_or_else(ModelEditError::stale)?;
        self.workspace
            .resolve_uri_for_path(identity)
            .or_else(|| Url::parse(identity).ok())
            .map(|uri| self.workspace.normalize_uri(&uri))
            .ok_or_else(ModelEditError::stale)
    }

    /// The published text of `document`, provided the editor still holds exactly that text.
    fn text(
        &self,
        document: sysml_query::resolved_slice::DocumentId,
    ) -> Result<&str, ModelEditError> {
        let published = self
            .model
            .source_text(document)
            .ok_or_else(ModelEditError::stale)?;
        if !self.current.borrow().contains(&document) {
            if self.workspace.editor_text(&self.uri(document)?) != Some(published) {
                return Err(ModelEditError::stale());
            }
            self.current.borrow_mut().insert(document);
        }
        Ok(published)
    }

    fn parsed(
        &self,
        document: sysml_query::resolved_slice::DocumentId,
    ) -> Result<sysml_query::syntax::ParsedSource, ModelEditError> {
        self.workspace
            .parsed(&self.uri(document)?)
            .ok_or_else(ModelEditError::stale)
    }

    fn slice(&self, location: SourceLocation) -> Result<&str, ModelEditError> {
        let text = self.text(location.document)?;
        let (start, end) = self.byte_range(location)?;
        Ok(&text[start..end])
    }

    /// The byte offsets of `location` in its document's published text.
    fn byte_range(&self, location: SourceLocation) -> Result<(usize, usize), ModelEditError> {
        let text = self.text(location.document)?;
        let lines = std::rc::Rc::clone(
            self.lines
                .borrow_mut()
                .entry(location.document)
                .or_insert_with(|| std::rc::Rc::new(crate::text::LineStarts::new(text))),
        );
        let offset =
            |position: TextPosition| lines.byte_offset(text, position.line, position.character);
        let range = location.range;
        let (start, end) = (offset(range.start), offset(range.end));
        start
            .zip(end)
            .filter(|(start, end)| start <= end && text.get(*start..*end).is_some())
            .ok_or_else(ModelEditError::stale)
    }

    /// The edits for `replacements`, provided each document still parses cleanly with them.
    fn text_edits(
        &self,
        replacements: Vec<(SourceLocation, String)>,
    ) -> Result<Vec<TextEditDto>, ModelEditError> {
        let mut by_document = BTreeMap::<_, Vec<(SourceLocation, String)>>::new();
        for (location, text) in replacements {
            if self.slice(location)? != text {
                by_document
                    .entry(location.document)
                    .or_default()
                    .push((location, text));
            }
        }
        let mut edits = Vec::new();
        for (document, mut replacements) in by_document {
            let uri = self.uri(document)?;
            let source = self.text(document)?;
            replacements.sort_by_key(|(location, _)| (location.range.start, location.range.end));
            let mut candidate = String::with_capacity(source.len());
            let mut cursor = 0;
            for (location, text) in &replacements {
                let (start, end) = self.byte_range(*location)?;
                if start < cursor {
                    return Err(ModelEditError::new(
                        "overlap",
                        "The edit changes one place twice.",
                    ));
                }
                candidate.push_str(&source[cursor..start]);
                candidate.push_str(text);
                cursor = end;
            }
            candidate.push_str(&source[cursor..]);
            let parsed = self.parsed(document)?;
            let reparsed = sysml_query::syntax::SyntaxService::new()
                .parse_text_with_language(&candidate, parsed.language());
            if !reparsed.is_clean() {
                return Err(ModelEditError::new(
                    "invalid-text",
                    "The new text is not valid SysML here.",
                ));
            }
            let path = self.workspace.path_for_uri(&uri);
            edits.extend(
                replacements
                    .into_iter()
                    .map(|(location, text)| TextEditDto {
                        path: path.clone(),
                        range: location.range,
                        replacement: text,
                    }),
            );
        }
        Ok(edits)
    }
}

/// What a prepared insertion shows to edit: a view's default name, else nothing.
fn default_name(member: &NewMember) -> String {
    match member {
        NewMember::View { name, .. } => name.to_string(),
        _ => String::new(),
    }
}

/// The source text that declares `member`, named `name` where it is named.
fn member_statement(member: &NewMember, name: &str) -> String {
    match member {
        NewMember::Usage {
            kind,
            typed_by: Some(definition),
        } => format!("{} {name} : {definition};", kind.keyword()),
        NewMember::Usage {
            kind,
            typed_by: None,
        } => format!("{} {name};", kind.keyword()),
        NewMember::Satisfy { requirement, by } => format!("satisfy {requirement} by {by};"),
        NewMember::Expose { element } => format!("expose {element};"),
        NewMember::Connect {
            from,
            to,
            interface: None,
        } => format!("connect {from} to {to};"),
        NewMember::Connect {
            from,
            to,
            interface: Some(interface),
        } => format!("interface : {interface} connect {from} to {to};"),
        NewMember::View {
            definition,
            expose,
            rendering,
            ..
        } => {
            let mut statement = format!("view {name} : {definition} {{\n    expose {expose};\n");
            if let Some(rendering) = rendering {
                statement.push_str(&format!("    render {rendering};\n"));
            }
            statement.push('}');
            statement
        }
    }
}

/// The replacement that inserts `member`, placed by `place`, and where the member it declares
/// starts. Nothing without a value; a view given an empty one takes its default name.
#[allow(clippy::type_complexity)]
fn insert(
    member: &NewMember,
    value: Option<&str>,
    place: impl Fn(&str) -> Result<(SourceLocation, String), ModelEditError>,
) -> Result<(Vec<(SourceLocation, String)>, Option<TextPosition>), ModelEditError> {
    let Some(value) = value else {
        return Ok((Vec::new(), None));
    };
    let name = match member {
        NewMember::View { name, .. } if value.is_empty() => name.as_ref(),
        _ => value,
    };
    let (location, text) = place(&member_statement(member, name))?;
    // The new member starts at the first non-blank character of the inserted line that
    // declares it.
    let declared = [format!(" {name};"), format!(" {name} :")];
    let at = declared
        .iter()
        .find_map(|spelled| text.find(spelled.as_str()))
        .filter(|_| !name.is_empty())
        .map(|name_at| {
            let line_start = text[..name_at].rfind('\n').map_or(0, |newline| newline + 1);
            let line = &text[line_start..];
            let content = line_start + (line.len() - line.trim_start().len());
            advance(location.range.start, &text[..content])
        });
    Ok((vec![(location, text)], at))
}

/// The position `text` ends at when written from `start`.
fn advance(start: TextPosition, text: &str) -> TextPosition {
    match text.rsplit_once('\n') {
        Some((before, last)) => TextPosition::new(
            start.line + before.matches('\n').count() as u32 + 1,
            crate::text::utf16_len(last),
        ),
        None => TextPosition::new(start.line, start.character + crate::text::utf16_len(text)),
    }
}

/// What deleting the declaration at `range` removes: its whole lines when nothing else is written
/// on them, else the declaration and the blanks after it.
fn deletion_range(text: &str, range: TextRange) -> TextRange {
    let first = crate::source_edit::line(text, range.start.line);
    let last = crate::source_edit::line(text, range.end.line);
    let before = crate::text::position_to_byte_offset(first, 0, range.start.character)
        .map(|offset| first[..offset].trim().is_empty());
    let after = crate::text::position_to_byte_offset(last, 0, range.end.character)
        .map(|offset| last[offset..].trim().is_empty());
    if before == Some(true) && after == Some(true) {
        let end = if (range.end.line as usize + 1) < text.split('\n').count() {
            TextPosition::new(range.end.line + 1, 0)
        } else {
            TextPosition::new(range.end.line, crate::text::utf16_len(last))
        };
        TextRange::new(TextPosition::new(range.start.line, 0), end)
    } else {
        let trailing = crate::text::position_to_byte_offset(last, 0, range.end.character)
            .map(|offset| last[offset..].len() - last[offset..].trim_start().len())
            .unwrap_or(0);
        TextRange::new(
            range.start,
            TextPosition::new(range.end.line, range.end.character + trailing as u32),
        )
    }
}

/// The documentation as the modeller reads it: without the comment's line margins.
fn documentation_text(body: &str) -> String {
    let lines = body.split('\n').collect::<Vec<_>>();
    if lines.len() == 1 {
        return body.trim().to_owned();
    }
    lines
        .iter()
        .map(|line| {
            let line = line.trim_start();
            let line = line.strip_prefix('*').unwrap_or(line);
            line.strip_prefix(' ').unwrap_or(line).trim_end()
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim_matches('\n')
        .to_owned()
}

/// Spell `text` as the body of the `doc` comment whose current body is `authored`, keeping its
/// layout: a one-line body stays on its line, and a multi-line body keeps its margin.
fn documentation_body<W: WorkspaceSnapshot>(
    sources: &Sources<'_, W>,
    body: SourceLocation,
    authored: &str,
    text: &str,
) -> Result<String, ModelEditError> {
    if text.contains("*/") || text.contains('\0') {
        return Err(ModelEditError::new(
            "invalid-value",
            "Documentation cannot contain a comment terminator or a null character.",
        ));
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim();
    if text == documentation_text(authored) {
        return Ok(authored.to_owned());
    }
    if !authored.contains('\n') && !text.contains('\n') {
        let leading = &authored[..authored.len() - authored.trim_start().len()];
        let trailing = &authored[authored.trim_end().len()..];
        return Ok(format!("{leading}{text}{trailing}"));
    }
    // The margin of the comment's continuation lines: the closing line's indentation when the
    // body already ends on its own line, else one column in from the line the comment opens on.
    let indent = match authored.rsplit_once('\n') {
        Some((_, tail)) if tail.trim().is_empty() => tail.to_owned(),
        _ => {
            let source = sources.text(body.document)?;
            let (start, _) = sources.byte_range(body)?;
            let line = source[..start].rsplit('\n').next().unwrap_or_default();
            let indent = &line[..line.len() - line.trim_start().len()];
            format!("{indent} ")
        }
    };
    let mut spelled = String::new();
    for line in text.split('\n') {
        spelled.push('\n');
        spelled.push_str(&indent);
        spelled.push('*');
        if !line.is_empty() {
            spelled.push(' ');
            spelled.push_str(line);
        }
    }
    spelled.push('\n');
    spelled.push_str(&indent);
    Ok(spelled)
}

#[cfg(test)]
mod tests {
    use super::documentation_text;

    #[test]
    fn documentation_text_drops_comment_margins() {
        assert_eq!(documentation_text(" One line. "), "One line.");
        assert_eq!(
            documentation_text("\n     * First.\n     *\n     * Third.\n     "),
            "First.\n\nThird."
        );
    }
}
