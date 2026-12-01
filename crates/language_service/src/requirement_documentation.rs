use sysml_query::resolved_slice::{
    AnnotationForm, ElementKind, PublishedModel, QueryAnswer, SourceLocation, SymbolId,
};

/// One authored documentation block on a requirement and, when requested, its new body.
pub struct DocumentationEdit {
    pub body: SourceLocation,
    pub text: String,
    pub replacement: Option<String>,
}

pub fn documentation_edit(
    model: &PublishedModel,
    element: SymbolId,
    replacement: Option<&str>,
) -> Result<DocumentationEdit, &'static str> {
    let QueryAnswer::Resolved(requirement) = model.inspection().inspect(element).answer else {
        return Err("The selected requirement is unavailable.");
    };
    if !matches!(
        requirement.kind,
        ElementKind::RequirementDefinition | ElementKind::RequirementUsage
    ) {
        return Err("The selected table row is not a requirement.");
    }
    let mut documentation = requirement
        .documentation
        .iter()
        .filter(|entry| entry.form == AnnotationForm::Documentation);
    let Some(documentation_entry) = documentation.next() else {
        return Err("The requirement has no authored documentation block to edit.");
    };
    if documentation.next().is_some() {
        return Err("The requirement has more than one documentation block. Edit the intended block in the source.");
    }
    let body = documentation_entry
        .body_source
        .ok_or("The documentation source range is unavailable.")?;
    let text = model
        .text(documentation_entry.text)
        .ok_or("The documentation text is unavailable.")?
        .trim()
        .to_owned();
    let replacement = replacement
        .map(|replacement| {
            if replacement.contains("*/") || replacement.contains('\0') {
                return Err(
                    "Documentation cannot contain a comment terminator or a null character.",
                );
            }
            let replacement = replacement.replace("\r\n", "\n").replace('\r', "\n");
            let replacement = replacement.trim();
            if replacement == text {
                return Ok(None);
            }
            let source = model
                .source_text(body.document)
                .ok_or("The documentation source is unavailable.")?;
            let offset = |position: sysml_query::resolved_slice::TextPosition| {
                crate::text::position_to_byte_offset(source, position.line, position.character)
                    .ok_or("The documentation source range is unavailable.")
            };
            let (start, end) = (offset(body.range.start)?, offset(body.range.end)?);
            let original = source
                .get(start..end)
                .ok_or("The documentation source range is unavailable.")?;
            let line = source[..start].rsplit('\n').next().unwrap_or_default();
            let formatted = if original.contains('\n') || replacement.contains('\n') {
                let indent = original
                    .rsplit_once('\n')
                    .map(|(_, tail)| tail)
                    .filter(|tail| tail.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        let indent: String =
                            line.chars().take_while(|ch| ch.is_whitespace()).collect();
                        format!("{indent} ")
                    });
                let mut body = String::new();
                for line in replacement.split('\n') {
                    body.push('\n');
                    body.push_str(&indent);
                    body.push('*');
                    if !line.is_empty() {
                        body.push(' ');
                        body.push_str(line);
                    }
                }
                body.push('\n');
                body.push_str(&indent);
                body
            } else {
                let leading = &original[..original.len() - original.trim_start().len()];
                let remaining = &original[leading.len()..];
                let trailing = &remaining[remaining.trim_end().len()..];
                format!("{leading}{replacement}{trailing}")
            };
            Ok(Some(formatted))
        })
        .transpose()?
        .flatten();
    Ok(DocumentationEdit {
        body,
        text,
        replacement,
    })
}
