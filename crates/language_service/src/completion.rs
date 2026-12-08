use std::collections::HashSet;

use sysml_query::resolved_slice::{ElementKind, ElementSource};
use sysml_query::resolved_slice::{TextPosition, TextRange};
use url::Url;

use crate::dto::{
    CompletionEditShape, CompletionItemDto, CompletionItemKindDto, CompletionItemLabelDetailsDto,
    CompletionResult, CompletionTextEditDto, ImportCompletionDto,
};
use crate::keywords::{keyword_doc, sysml_keywords};
use crate::text::{completion_prefix, line_prefix_at_position, position_in_previous_revision};
use crate::workspace::WorkspaceSnapshot;

/// The definition kinds offered when a typed declaration gives no narrower expectation.
pub const DEFAULT_TYPE_LOOKUP_KINDS: &[ElementKind] = &[
    ElementKind::PartDefinition,
    ElementKind::PortDefinition,
    ElementKind::InterfaceDefinition,
    ElementKind::ItemDefinition,
    ElementKind::AttributeDefinition,
    ElementKind::ActionDefinition,
    ElementKind::OccurrenceDefinition,
    ElementKind::FlowConnectionDefinition,
    ElementKind::AllocationDefinition,
    ElementKind::StateDefinition,
    ElementKind::RequirementDefinition,
    ElementKind::UseCaseDefinition,
    ElementKind::ConcernDefinition,
    ElementKind::Classifier,
    ElementKind::Class,
    ElementKind::Structure,
    ElementKind::DataType,
];
const TIER_CONTEXTUAL_SNIPPET: i32 = 7000;
const TIER_EXACT_SEMANTIC: i32 = 6000;
const TIER_CONTEXT_COMPATIBLE_SAME_SCOPE: i32 = 5000;
const TIER_SAME_FILE_COMPATIBLE: i32 = 4000;
const TIER_WORKSPACE_COMPATIBLE: i32 = 3000;
const TIER_KEYWORD_FALLBACK: i32 = 2000;
const TIER_GENERIC_SYMBOL: i32 = 1000;

/// Completion context detected from the line prefix at the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletionContext {
    TopLevelKeyword {
        prefix: String,
    },
    TypeReference {
        prefix: String,
        qualifier: Option<String>,
        expected_kinds: Vec<ElementKind>,
        /// Whether only `expected_kinds` (and packages) are offered: set where the slot's
        /// declaration names its kind. Otherwise they are only ranked first.
        only_expected: bool,
        /// The keyword of the definition a "create" item declares when nothing fits: set for a
        /// usage's type and a definition's specialization.
        creates: Option<&'static str>,
    },
    QualifiedReference {
        prefix: String,
        qualifier: String,
    },
    MemberReference {
        prefix: String,
        receiver: String,
    },
    DeclarationName {
        prefix: String,
    },
    DeclarationModifier {
        prefix: String,
        keyword: String,
    },
    BodyStatement {
        prefix: String,
    },
    General {
        prefix: String,
    },
}

impl CompletionContext {
    fn prefix(&self) -> &str {
        match self {
            CompletionContext::TopLevelKeyword { prefix }
            | CompletionContext::TypeReference { prefix, .. }
            | CompletionContext::QualifiedReference { prefix, .. }
            | CompletionContext::MemberReference { prefix, .. }
            | CompletionContext::DeclarationName { prefix }
            | CompletionContext::DeclarationModifier { prefix, .. }
            | CompletionContext::BodyStatement { prefix }
            | CompletionContext::General { prefix } => prefix,
        }
    }
}

#[derive(Debug, Clone)]
struct CompletionCandidate {
    label: String,
    item: CompletionItemDto,
    /// The candidate's published element kind, where it came from a model member.
    ///
    /// Ranking matches on this rather than on `item.detail`, which is an English label built for
    /// display. Comparing display text was how the kind filter silently stopped matching.
    element_kind: Option<ElementKind>,
    tier: i32,
    score: i32,
    /// Where it is declared, ranking the workspace before libraries and those before the standard
    /// library among otherwise equal candidates.
    source_rank: u8,
}

#[derive(Debug, Default)]
struct CompletionSemanticHints {
    same_file_uri: Option<Url>,
    preferred_names: HashSet<String>,
    container_names: HashSet<String>,
}

/// Compute protocol-neutral completion items for a document path and cursor position.
pub fn complete(
    workspace: &impl WorkspaceSnapshot,
    document_path: &str,
    position: TextPosition,
) -> Option<CompletionResult> {
    complete_with_imports(workspace, document_path, position, true)
}

/// Hosts without guarded completion-import support can keep the ordinary completion path.
pub fn complete_with_imports(
    workspace: &impl WorkspaceSnapshot,
    document_path: &str,
    position: TextPosition,
    include_imports: bool,
) -> Option<CompletionResult> {
    let uri = workspace.resolve_uri_for_path(document_path)?;
    let published_text = workspace.document_text(&uri)?;
    // The context and the replaced range are read from what the user is typing; the symbols come
    // from the publication, anchored at the cursor's position in the revision it was built from.
    let editor_text = workspace.editor_text(&uri).unwrap_or(published_text);
    let predates_source = editor_text != published_text;
    let semantic_position = position_in_previous_revision(published_text, editor_text, position);
    let text_before =
        crate::text::position_to_byte_offset(editor_text, position.line, position.character)
            .and_then(|offset| editor_text.get(..offset))
            .map(std::borrow::Cow::Borrowed)
            .unwrap_or_else(|| {
                std::borrow::Cow::Owned(line_prefix_at_position(
                    editor_text,
                    position.line,
                    position.character,
                ))
            });
    let context = refine_completion_context(detect_completion_context(&text_before));
    let hints = completion_semantic_hints(workspace, &uri, &context);
    let edit_shape = completion_edit_shape(position, context.prefix());
    let mut imports_truncated = false;
    let mut items = rank_completion_candidates(collect_completion_candidates(
        workspace,
        &uri,
        semantic_position,
        &context,
        &hints,
        &edit_shape,
        (include_imports && !predates_source).then_some(&mut imports_truncated),
    ));
    items.extend(create_definition_item(
        workspace,
        &uri,
        editor_text,
        &context,
        &edit_shape,
        &items,
    ));
    let mut semantic_status = workspace
        .published_model()
        .map(|model| {
            crate::dto::SemanticResultStatus::from_publication(model.publication().completeness())
        })
        .unwrap_or_default();
    semantic_status.predates_source = predates_source;
    Some(CompletionResult {
        items,
        is_incomplete: imports_truncated || !semantic_status.is_complete(),
        semantic_status,
    })
}

/// When nothing offered fits the name typed in a type position, an item that keeps the name and
/// declares the missing definition in the enclosing package, above the member the usage is in,
/// placed by the same rule as the create-definition quick fix.
fn create_definition_item(
    workspace: &impl WorkspaceSnapshot,
    uri: &Url,
    editor_text: &str,
    context: &CompletionContext,
    edit_shape: &CompletionEditShape,
    offered: &[CompletionItemDto],
) -> Option<CompletionItemDto> {
    let CompletionContext::TypeReference {
        prefix,
        qualifier: None,
        creates: Some(keyword),
        ..
    } = context
    else {
        return None;
    };
    let mut characters = prefix.chars();
    let valid = characters
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && characters.all(|ch| ch.is_alphanumeric() || ch == '_')
        && !sysml_query::syntax::is_reserved_keyword(prefix);
    let lowered = prefix.to_lowercase();
    if !valid
        || offered
            .iter()
            .any(|item| item.label.to_lowercase().starts_with(&lowered))
    {
        return None;
    }
    let declaration = format!("{keyword} def {prefix};");
    let language = workspace
        .parsed(uri)
        .map(|parsed| parsed.language())
        .unwrap_or_default();
    let parsed =
        sysml_query::syntax::SyntaxService::new().parse_text_with_language(editor_text, language);
    let cursor = edit_shape.replace_range.start.line;
    let outline = parsed.outline();
    let package = innermost_package(&outline, cursor);
    // Not where a member of that namespace already has the name, of whatever kind.
    let members = package
        .as_ref()
        .map_or(outline.as_slice(), |package| package.children.as_slice());
    if members.iter().any(|member| {
        member.name == *prefix || member.short_name.as_deref() == Some(prefix.as_str())
    }) {
        return None;
    }
    let (at, text) = crate::source_edit::above_holding_member(
        editor_text,
        package.as_ref(),
        &outline,
        cursor,
        &declaration,
    )?;
    Some(CompletionItemDto {
        label: format!("Create {keyword} def {prefix}"),
        kind: Some(CompletionItemKindDto::Snippet),
        detail: Some(format!("Declare `{keyword} def {prefix}` and use it here")),
        documentation: None,
        documentation_is_markdown: false,
        label_details: None,
        filter_text: Some(prefix.clone()),
        text_edit: Some(CompletionTextEditDto {
            range: edit_shape.replace_range,
            new_text: prefix.clone(),
        }),
        insert_text_format_snippet: false,
        // Last: it is offered only when nothing else fits.
        sort_text: Some("zzzz_create".to_owned()),
        preselect: false,
        deprecated: false,
        resolve_detail: None,
        resolve_documentation: None,
        import: None,
        additional_edits: vec![crate::dto::TextEditDto {
            path: workspace.path_for_uri(uri),
            range: TextRange::new(at, at),
            replacement: text,
        }],
        retrigger: false,
    })
}

/// The innermost package or library package whose declaration spans `line`.
fn innermost_package(
    nodes: &[sysml_query::syntax::SyntaxOutlineNode],
    line: u32,
) -> Option<sysml_query::syntax::SyntaxOutlineNode> {
    use sysml_query::syntax::SyntaxOutlineKind;
    nodes
        .iter()
        .filter(|node| {
            matches!(
                node.kind,
                SyntaxOutlineKind::Package | SyntaxOutlineKind::LibraryPackage
            ) && node.range.start_line <= line
                && line <= node.range.end_line
        })
        .map(|node| innermost_package(&node.children, line).unwrap_or_else(|| node.clone()))
        .next()
}

/// The kinds of element that may fill a type position: what types a usage of its keyword, or
/// what a definition of it specializes; for a usage's `:>` or `redefines`, usages of its kind.
/// `None` where no usage kind owns the keyword.
pub fn slot_type_kinds(slot: &sysml_query::syntax::SyntaxTypeSlot) -> Option<Vec<ElementKind>> {
    use sysml_query::resolved_slice::UsageKind;
    use sysml_query::syntax::SyntaxTypeRelation as Relation;
    let kind = UsageKind::from_keyword(slot.keyword)?;
    match (slot.definition, slot.relation) {
        (_, Relation::Typing) | (true, Relation::Specialization) => Some(
            ElementKind::ALL
                .iter()
                .copied()
                .filter(|candidate| kind.typed_by(*candidate))
                .collect(),
        ),
        (false, _) => Some(vec![kind.usage_kind()]),
        (true, Relation::Redefinition) => None,
    }
}

/// The completion context at the end of `text_before`: the editor text up to the cursor, or the
/// cursor's line up to it.
pub fn detect_completion_context(text_before: &str) -> CompletionContext {
    // A type position names the kinds that fill it, whatever modifiers or line breaks precede it.
    if let Some(slot) = sysml_query::syntax::type_slot_before(text_before, text_before.len()) {
        if let Some(expected_kinds) = slot_type_kinds(&slot) {
            let (qualifier, prefix) = match slot.prefix.rsplit_once("::") {
                Some((qualifier, prefix)) => {
                    (Some(qualifier.trim().to_owned()), prefix.trim().to_owned())
                }
                None => (None, slot.prefix.to_owned()),
            };
            let creates = match (slot.definition, slot.relation) {
                (_, sysml_query::syntax::SyntaxTypeRelation::Typing)
                | (true, sysml_query::syntax::SyntaxTypeRelation::Specialization) => {
                    sysml_query::resolved_slice::UsageKind::from_keyword(slot.keyword)
                        .map(|kind| kind.keyword())
                }
                _ => None,
            };
            return CompletionContext::TypeReference {
                prefix,
                qualifier,
                expected_kinds,
                only_expected: true,
                creates,
            };
        }
    }
    let line_prefix = text_before.rsplit('\n').next().unwrap_or(text_before);
    if let Some(keyword) = detect_trailing_keyword_modifier_context(line_prefix) {
        return CompletionContext::DeclarationModifier {
            prefix: String::new(),
            keyword,
        };
    }

    let trimmed = line_prefix.trim_end();
    if trimmed.is_empty() {
        return CompletionContext::TopLevelKeyword {
            prefix: String::new(),
        };
    }
    if trimmed.trim_start().starts_with("//") {
        return CompletionContext::General {
            prefix: completion_prefix(trimmed).to_string(),
        };
    }

    let (mut token_start, mut raw_token) = completion_token(trimmed);
    // A trailing single `:` is the typing operator just typed, not part of the name being
    // completed: `part engine:` asks for a type exactly as `part engine : ` does.
    if raw_token.ends_with(':') && !raw_token.ends_with("::") {
        token_start = trimmed.len();
        raw_token = "";
    }
    let before_token = &trimmed[..token_start];

    if let Some((expected_kinds, qualifier, prefix)) =
        detect_type_reference_context(before_token, raw_token)
    {
        return CompletionContext::TypeReference {
            prefix,
            qualifier,
            expected_kinds,
            only_expected: false,
            creates: None,
        };
    }

    if let Some((keyword, prefix)) = detect_declaration_modifier_context(before_token, raw_token) {
        return CompletionContext::DeclarationModifier { prefix, keyword };
    }

    if let Some(prefix) = detect_declaration_name_context(before_token, raw_token) {
        return CompletionContext::DeclarationName { prefix };
    }

    if let Some((receiver, prefix)) = raw_token.rsplit_once('.') {
        if !receiver.is_empty() {
            return CompletionContext::MemberReference {
                prefix: prefix.to_string(),
                receiver: receiver.to_string(),
            };
        }
    }

    if let Some((qualifier, prefix)) = raw_token.rsplit_once("::") {
        if !qualifier.is_empty() {
            return CompletionContext::QualifiedReference {
                prefix: prefix.to_string(),
                qualifier: qualifier.to_string(),
            };
        }
    }

    if before_token.trim().is_empty() {
        return CompletionContext::TopLevelKeyword {
            prefix: raw_token.to_string(),
        };
    }

    if before_token.trim_end().ends_with('{') {
        return CompletionContext::BodyStatement {
            prefix: raw_token.to_string(),
        };
    }

    CompletionContext::General {
        prefix: raw_token.to_string(),
    }
}

pub fn completion_edit_shape(pos: TextPosition, prefix: &str) -> CompletionEditShape {
    CompletionEditShape {
        replace_range: TextRange::new(
            TextPosition::new(
                pos.line,
                pos.character.saturating_sub(crate::text::utf16_len(prefix)),
            ),
            pos,
        ),
    }
}

fn completion_token(trimmed_line_prefix: &str) -> (usize, &str) {
    fn is_completion_token_char(c: char) -> bool {
        c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '>')
    }

    let mut start = trimmed_line_prefix.len();
    for (idx, ch) in trimmed_line_prefix.char_indices().rev() {
        if is_completion_token_char(ch) {
            start = idx;
        } else {
            break;
        }
    }
    (start, trimmed_line_prefix.get(start..).unwrap_or(""))
}

/// A `:` after a declaration the type-slot rule does not cover (`subject s :`) still asks for a
/// type, of any definition kind.
fn detect_type_reference_context(
    before_token: &str,
    raw_token: &str,
) -> Option<(Vec<ElementKind>, Option<String>, String)> {
    let before_trimmed = before_token.trim_end();
    if !before_trimmed.ends_with(':') || before_trimmed.ends_with("::") {
        return None;
    }
    let (qualifier, prefix) = if let Some((qualifier, prefix)) = raw_token.rsplit_once("::") {
        (Some(qualifier.to_string()), prefix.to_string())
    } else {
        (None, raw_token.to_string())
    };
    Some((DEFAULT_TYPE_LOOKUP_KINDS.to_vec(), qualifier, prefix))
}

fn detect_declaration_modifier_context(
    before_token: &str,
    raw_token: &str,
) -> Option<(String, String)> {
    let keyword = declaration_keyword(before_token)?;
    Some((keyword.to_string(), raw_token.to_string()))
}

fn detect_trailing_keyword_modifier_context(line_prefix: &str) -> Option<String> {
    let trimmed = line_prefix.trim_end_matches([' ', '\t']);
    if trimmed.len() == line_prefix.len() {
        return None;
    }
    declaration_keyword(trimmed).map(str::to_string)
}

fn detect_declaration_name_context(before_token: &str, raw_token: &str) -> Option<String> {
    let keyword = declaration_keyword(before_token)?;
    if keyword == "def" {
        return None;
    }
    if raw_token.is_empty() {
        return None;
    }
    Some(raw_token.to_string())
}

fn declaration_keyword(prefix: &str) -> Option<&str> {
    let trimmed = prefix.trim();
    matches!(
        trimmed,
        "package" | "part" | "port" | "attribute" | "action" | "def"
    )
    .then_some(trimmed)
}

fn refine_completion_context(context: CompletionContext) -> CompletionContext {
    match context {
        CompletionContext::TopLevelKeyword { prefix }
        | CompletionContext::General { prefix }
        | CompletionContext::BodyStatement { prefix }
            if prefix.is_empty() =>
        {
            CompletionContext::TopLevelKeyword { prefix }
        }
        other => other,
    }
}

fn completion_semantic_hints(
    workspace: &impl WorkspaceSnapshot,
    uri: &Url,
    context: &CompletionContext,
) -> CompletionSemanticHints {
    if !workspace.supports_semantic_queries() {
        return CompletionSemanticHints::default();
    }

    let mut hints = CompletionSemanticHints {
        same_file_uri: Some(workspace.normalize_uri(uri)),
        ..CompletionSemanticHints::default()
    };

    match context {
        CompletionContext::TypeReference {
            qualifier: Some(qualifier),
            ..
        }
        | CompletionContext::QualifiedReference { qualifier, .. } => {
            hints.preferred_names.insert(qualifier.clone());
        }
        CompletionContext::MemberReference { receiver, .. } => {
            hints.preferred_names.insert(receiver.clone());
        }
        _ => {}
    }

    hints
}

fn collect_completion_candidates(
    workspace: &impl WorkspaceSnapshot,
    uri: &Url,
    semantic_position: TextPosition,
    context: &CompletionContext,
    hints: &CompletionSemanticHints,
    edit_shape: &CompletionEditShape,
    imports_truncated: Option<&mut bool>,
) -> Vec<CompletionCandidate> {
    let mut candidates = Vec::new();
    collect_snippet_candidates(context, edit_shape, &mut candidates);
    collect_keyword_candidates(context, edit_shape, &mut candidates);
    collect_symbol_candidates(
        workspace,
        uri,
        semantic_position,
        context,
        hints,
        edit_shape,
        &mut candidates,
    );
    if let Some(imports_truncated) = imports_truncated {
        *imports_truncated =
            collect_import_candidates(workspace, uri, context, edit_shape, &mut candidates);
    }
    // A type position offers only what can fill it, and the namespaces a qualified name passes.
    if let CompletionContext::TypeReference {
        expected_kinds,
        only_expected: true,
        ..
    } = context
    {
        candidates.retain(|candidate| {
            candidate.element_kind.is_some_and(|kind| {
                expected_kinds.contains(&kind)
                    || matches!(kind, ElementKind::Package | ElementKind::LibraryPackage)
            })
        });
    }
    rank_candidates_in_place(context, hints, &mut candidates);
    dedupe_completion_candidates(candidates)
}

/// Returns whether more import candidates exist than this request offered.
fn collect_import_candidates(
    workspace: &impl WorkspaceSnapshot,
    uri: &Url,
    context: &CompletionContext,
    edit_shape: &CompletionEditShape,
    out: &mut Vec<CompletionCandidate>,
) -> bool {
    let (prefix, expected_kinds): (&str, &[ElementKind]) = match context {
        CompletionContext::TypeReference {
            prefix,
            qualifier: None,
            expected_kinds,
            ..
        } => (prefix, expected_kinds.as_slice()),
        // Inline packages/comments can leave the line-prefix recovery in General. The canonical
        // query still requires an authored typing/specialization slot and owns its kind filter.
        CompletionContext::General { prefix } | CompletionContext::BodyStatement { prefix } => {
            (prefix, &[])
        }
        _ => return false,
    };
    let Some(model) = workspace.published_model() else {
        return false;
    };
    let sysml_query::resolved_slice::QueryAnswer::Resolved(imports) = model
        .completion()
        .import_candidates(
            uri.as_str(),
            edit_shape.replace_range.start,
            prefix,
            expected_kinds,
        )
        .answer
    else {
        return false;
    };
    for choice in imports.choices {
        let Some(token) = model.symbol_token(choice.candidate.target) else {
            continue;
        };
        let Some(path) = model.edits().import_path(choice.candidate.target) else {
            continue;
        };
        let Some(spelling) = model
            .edits()
            .import_reference_spelling(choice.candidate.target)
        else {
            continue;
        };
        let name = model
            .symbol_name(choice.candidate.target)
            .unwrap_or(&spelling)
            .to_owned();
        let detail = format!(
            "{} — import {path}",
            element_kind_label(choice.candidate.kind)
        );
        out.push(CompletionCandidate {
            label: name.clone(),
            element_kind: Some(choice.candidate.kind),
            tier: TIER_WORKSPACE_COMPATIBLE - i32::from(choice.candidate.library),
            score: 0,
            source_rank: u8::from(choice.candidate.library),
            item: CompletionItemDto {
                label: name.clone(),
                kind: Some(element_kind_to_completion_kind(choice.candidate.kind)),
                detail: Some(detail.clone()),
                documentation: None,
                documentation_is_markdown: false,
                label_details: Some(CompletionItemLabelDetailsDto {
                    detail: Some(" (auto import)".into()),
                    description: Some(path),
                }),
                filter_text: Some(name),
                text_edit: Some(CompletionTextEditDto {
                    range: choice.range,
                    new_text: spelling,
                }),
                insert_text_format_snippet: false,
                sort_text: None,
                preselect: false,
                deprecated: false,
                resolve_detail: Some(detail),
                resolve_documentation: None,
                import: Some(ImportCompletionDto {
                    target_token: token.as_str().to_owned(),
                    position: choice.range.start,
                }),
                additional_edits: Vec::new(),
                retrigger: false,
            },
        });
    }
    imports.truncated
}

fn collect_snippet_candidates(
    context: &CompletionContext,
    edit_shape: &CompletionEditShape,
    out: &mut Vec<CompletionCandidate>,
) {
    match context {
        CompletionContext::DeclarationModifier { keyword, .. } => {
            out.push(snippet_candidate(
                "def",
                format!("{keyword} definition"),
                "Declare a reusable definition",
                "def ${1:Name} {\n\t$0\n}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
        }
        CompletionContext::TopLevelKeyword { .. } | CompletionContext::BodyStatement { .. } => {
            let mut part_def_candidate = snippet_candidate(
                "part def",
                "part definition",
                "Declare a reusable part definition",
                "part def ${1:Name} {\n\t$0\n}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            );
            part_def_candidate.score = 40;
            out.push(part_def_candidate);
            out.push(snippet_candidate(
                "part",
                "part usage",
                "Declare a typed part usage",
                "part ${1:name} : ${2:Type}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
            out.push(snippet_candidate(
                "port",
                "port usage",
                "Declare a typed port usage",
                "port ${1:name} : ${2:PortType}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
            out.push(snippet_candidate(
                "attribute",
                "attribute usage",
                "Declare a typed attribute usage",
                "attribute ${1:name} : ${2:AttributeType}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
            out.push(snippet_candidate(
                "requirement def",
                "requirement definition",
                "Declare a reusable requirement definition",
                "requirement def ${1:Name} {\n\tdoc /* $2 */\n\t$0\n}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
            out.push(snippet_candidate(
                "interface def",
                "interface definition",
                "Declare a reusable interface definition",
                "interface def ${1:Name} {\n\t$0\n}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
            out.push(snippet_candidate(
                "action def",
                "action definition",
                "Declare a reusable action definition",
                "action def ${1:Name} {\n\t$0\n}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
            out.push(snippet_candidate(
                "connect",
                "connection usage",
                "Connect two ports or parts",
                "connect ${1:source} to ${2:target}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
            out.push(snippet_candidate(
                "import",
                "import statement",
                "Import a package or its members",
                "import ${1:Package::*}",
                CompletionItemKindDto::Snippet,
                edit_shape,
            ));
        }
        _ => {}
    }
}

fn snippet_candidate(
    label: &str,
    detail: impl Into<String>,
    documentation: impl Into<String>,
    snippet: &str,
    kind: CompletionItemKindDto,
    edit_shape: &CompletionEditShape,
) -> CompletionCandidate {
    let detail = detail.into();
    let documentation = documentation.into();
    CompletionCandidate {
        label: label.to_string(),
        element_kind: None,
        item: CompletionItemDto {
            label: label.to_string(),
            kind: Some(kind),
            detail: Some(detail.clone()),
            documentation: Some(documentation.clone()),
            documentation_is_markdown: false,
            label_details: None,
            filter_text: Some(label.to_string()),
            text_edit: Some(CompletionTextEditDto {
                range: edit_shape.replace_range,
                new_text: snippet.to_string(),
            }),
            insert_text_format_snippet: true,
            sort_text: None,
            preselect: false,
            deprecated: false,
            resolve_detail: Some(detail),
            resolve_documentation: Some(documentation),
            import: None,
            additional_edits: Vec::new(),
            retrigger: false,
        },
        tier: TIER_CONTEXTUAL_SNIPPET,
        score: 0,
        source_rank: 0,
    }
}

fn collect_keyword_candidates(
    context: &CompletionContext,
    edit_shape: &CompletionEditShape,
    out: &mut Vec<CompletionCandidate>,
) {
    let keywords: &[&str] = match context {
        CompletionContext::TopLevelKeyword { .. } | CompletionContext::BodyStatement { .. } => {
            sysml_keywords()
        }
        _ => &[],
    };

    for keyword in keywords {
        out.push(CompletionCandidate {
            label: (*keyword).to_string(),
            element_kind: None,
            item: CompletionItemDto {
                label: (*keyword).to_string(),
                kind: Some(CompletionItemKindDto::Keyword),
                detail: Some("keyword".to_string()),
                documentation: keyword_doc(keyword).map(str::to_string),
                documentation_is_markdown: false,
                label_details: None,
                filter_text: Some((*keyword).to_string()),
                text_edit: Some(CompletionTextEditDto {
                    range: edit_shape.replace_range,
                    new_text: (*keyword).to_string(),
                }),
                insert_text_format_snippet: false,
                sort_text: None,
                preselect: false,
                deprecated: false,
                resolve_detail: None,
                resolve_documentation: None,
                import: None,
                additional_edits: Vec::new(),
                retrigger: false,
            },
            tier: TIER_KEYWORD_FALLBACK,
            score: 0,
            source_rank: 0,
        });
    }
}

fn collect_symbol_candidates(
    workspace: &impl WorkspaceSnapshot,
    current_uri: &Url,
    semantic_position: TextPosition,
    context: &CompletionContext,
    hints: &CompletionSemanticHints,
    edit_shape: &CompletionEditShape,
    out: &mut Vec<CompletionCandidate>,
) {
    // Declaring a new name (or right after `def`) is not a symbol-reference position.
    if matches!(
        context,
        CompletionContext::DeclarationName { .. } | CompletionContext::DeclarationModifier { .. }
    ) {
        return;
    }

    let prefix = context.prefix().to_lowercase();

    // Without a typed prefix, positions that also offer keyword/snippet completions
    // would otherwise dump the entire workspace symbol table.
    if prefix.is_empty()
        && matches!(
            context,
            CompletionContext::TopLevelKeyword { .. }
                | CompletionContext::BodyStatement { .. }
                | CompletionContext::General { .. }
        )
    {
        return;
    }

    let qualifier = match context {
        CompletionContext::TypeReference {
            qualifier: Some(qualifier),
            ..
        }
        | CompletionContext::QualifiedReference { qualifier, .. } => Some(qualifier.as_str()),
        CompletionContext::MemberReference { receiver, .. } => Some(receiver.as_str()),
        _ => None,
    };

    let Some(model) = workspace.published_model() else {
        return;
    };
    let completion = model.completion();
    let outcome = completion.visible_members(
        current_uri.as_str(),
        semantic_position,
        qualifier.map(|value| value.trim_end_matches(':')),
    );
    let mut members = match outcome.answer {
        sysml_query::resolved_slice::QueryAnswer::Resolved(members) => {
            members.iter().collect::<Vec<_>>()
        }
        _ => return,
    };
    members.sort_by_key(|a| a.symbol());
    members.dedup_by(|a, b| a.symbol() == b.symbol());
    for member in members {
        let name = member.name().to_string();
        if !prefix.is_empty() && !name.to_lowercase().contains(&prefix) {
            continue;
        }
        let detail = Some(element_kind_label(member.kind()).to_string());
        let source = member.source();
        // A package in a type position is a step towards the type: it inserts `Package::` and
        // completion opens again on its members.
        let opens_package = matches!(context, CompletionContext::TypeReference { .. })
            && matches!(
                member.kind(),
                ElementKind::Package | ElementKind::LibraryPackage
            );
        let inserted = if opens_package {
            format!("{name}::")
        } else {
            name.clone()
        };
        let documentation = Some(format!(
            "**{}**\n\nQualified name: `{}`",
            name,
            member.qualified_name()
        ));
        let label_details = Some(CompletionItemLabelDetailsDto {
            detail: Some(format!(" - {}", member.kind())),
            description: Some(match (source, member.container_name()) {
                (ElementSource::StandardLibrary, Some(owner)) => {
                    format!("{owner} · standard library")
                }
                (ElementSource::StandardLibrary, None) => "standard library".to_owned(),
                (ElementSource::Library, Some(owner)) => {
                    format!(
                        "{owner} · {}",
                        library_label(workspace, member.declaring_document())
                    )
                }
                (ElementSource::Library, None) => {
                    library_label(workspace, member.declaring_document())
                }
                (_, Some(owner)) => owner.to_owned(),
                (_, None) => {
                    let document = member.declaring_document();
                    document.rsplit('/').next().unwrap_or(document).to_owned()
                }
            }),
        });
        let kind = Some(element_kind_to_completion_kind(member.kind()));
        out.push(CompletionCandidate {
            label: name.clone(),
            element_kind: Some(member.kind()),
            item: CompletionItemDto {
                label: name.clone(),
                kind,
                detail: detail.clone(),
                documentation: documentation.clone(),
                documentation_is_markdown: documentation
                    .as_ref()
                    .is_some_and(|doc| doc.contains("```")),
                label_details,
                filter_text: Some(name.clone()),
                text_edit: Some(CompletionTextEditDto {
                    range: edit_shape.replace_range,
                    new_text: inserted,
                }),
                insert_text_format_snippet: false,
                sort_text: None,
                preselect: false,
                deprecated: false,
                resolve_detail: detail,
                resolve_documentation: documentation,
                import: None,
                additional_edits: Vec::new(),
                retrigger: opens_package,
            },
            tier: if qualifier.is_some() {
                TIER_CONTEXT_COMPATIBLE_SAME_SCOPE
            } else if hints
                .same_file_uri
                .as_ref()
                .is_some_and(|uri| uri.as_str() == member.declaring_document())
            {
                TIER_SAME_FILE_COMPATIBLE
            } else {
                TIER_GENERIC_SYMBOL
            },
            score: 0,
            source_rank: match source {
                ElementSource::Workspace => 0,
                ElementSource::Library | ElementSource::External => 1,
                ElementSource::StandardLibrary => 2,
            },
        });
    }
}

/// Which library a library document belongs to, as completion names it: a managed library by its
/// name, any other by the folder of its library root, else "library".
fn library_label(workspace: &impl WorkspaceSnapshot, document: &str) -> String {
    library_label_under(workspace.library_paths(), document)
}

/// [`library_label`] given the library roots.
fn library_label_under(roots: &[Url], document: &str) -> String {
    let Some(root) = roots
        .iter()
        .filter(|root| {
            document
                .strip_prefix(root.as_str().trim_end_matches('/'))
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .max_by_key(|root| root.as_str().len())
    else {
        return "library".to_owned();
    };
    let segments = root
        .path_segments()
        .map(|segments| {
            segments
                .filter(|segment| !segment.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    // A managed library is installed at `.../kpar-libraries/<id>/versions/<version>`.
    if let Some(at) = segments
        .iter()
        .position(|segment| *segment == "kpar-libraries")
    {
        return match segments.get(at + 1).copied() {
            Some("domain") => "Elan8 domain".to_owned(),
            Some("renderings") => "Spec42 renderings".to_owned(),
            Some(id) => id.to_owned(),
            None => "library".to_owned(),
        };
    }
    segments
        .last()
        .map_or_else(|| "library".to_owned(), |folder| percent_decode(folder))
}

/// A path segment with its `%XX` escapes decoded, as a folder name reads.
fn percent_decode(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if let Some(byte) = segment
                .get(index + 1..index + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The editor icon for a published element kind.
///
/// Takes `ElementKind` rather than a string: this function used to match display labels such as
/// `"part def"` while being handed the raw debug spelling `"PartDefinition"`, so no arm ever fired
/// and every completion item was rendered as `Reference`. With the enum the mismatch cannot be
/// expressed.
fn element_kind_to_completion_kind(kind: ElementKind) -> CompletionItemKindDto {
    match kind {
        ElementKind::Package | ElementKind::LibraryPackage | ElementKind::Namespace => {
            CompletionItemKindDto::Module
        }
        ElementKind::PartDefinition
        | ElementKind::ItemDefinition
        | ElementKind::OccurrenceDefinition
        | ElementKind::Definition
        | ElementKind::Usage
        | ElementKind::Class
        | ElementKind::Classifier
        | ElementKind::Structure
        | ElementKind::Association
        | ElementKind::AssociationStructure
        | ElementKind::DataType
        | ElementKind::Metaclass => CompletionItemKindDto::Class,
        ElementKind::PortDefinition
        | ElementKind::InterfaceDefinition
        | ElementKind::InterfaceUsage => CompletionItemKindDto::Interface,
        ElementKind::ActionDefinition
        | ElementKind::ActionUsage
        | ElementKind::CalculationDefinition
        | ElementKind::CalculationUsage
        | ElementKind::Behavior
        | ElementKind::Function
        | ElementKind::Predicate
        | ElementKind::Interaction
        | ElementKind::Step
        | ElementKind::Expression
        | ElementKind::BooleanExpression => CompletionItemKindDto::Function,
        ElementKind::AttributeDefinition | ElementKind::AttributeUsage | ElementKind::Feature => {
            CompletionItemKindDto::Property
        }
        ElementKind::PartUsage
        | ElementKind::ItemUsage
        | ElementKind::OccurrenceUsage
        | ElementKind::PortUsage
        | ElementKind::ReferenceUsage
        | ElementKind::ForLoopVariable => CompletionItemKindDto::Variable,
        ElementKind::RequirementDefinition
        | ElementKind::CaseDefinition
        | ElementKind::AnalysisCaseDefinition
        | ElementKind::UseCaseDefinition
        | ElementKind::VerificationCaseDefinition
        | ElementKind::ConcernDefinition
        | ElementKind::ConstraintDefinition => CompletionItemKindDto::Event,
        // `CompletionItemKindDto` has no `Enum` variant; an enumeration definition is a
        // classifier, so `Class` is the closest available icon.
        ElementKind::EnumerationDefinition => CompletionItemKindDto::Class,
        _ => CompletionItemKindDto::Reference,
    }
}

/// The surface-syntax label shown in a completion item's detail text.
pub(crate) fn element_kind_label(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::PartDefinition => "part def",
        ElementKind::PortDefinition => "port def",
        ElementKind::InterfaceDefinition => "interface def",
        ElementKind::ItemDefinition => "item def",
        ElementKind::AttributeDefinition => "attribute def",
        ElementKind::ActionDefinition => "action def",
        ElementKind::OccurrenceDefinition => "occurrence def",
        ElementKind::FlowConnectionDefinition => "flow def",
        ElementKind::AllocationDefinition => "allocation def",
        ElementKind::StateDefinition => "state def",
        ElementKind::RequirementDefinition => "requirement def",
        ElementKind::UseCaseDefinition => "use case def",
        ElementKind::ConcernDefinition => "concern def",
        ElementKind::EnumerationDefinition => "enum def",
        ElementKind::Package | ElementKind::LibraryPackage => "package",
        ElementKind::PartUsage => "part",
        ElementKind::PortUsage => "port",
        ElementKind::ItemUsage => "item",
        ElementKind::AttributeUsage => "attribute",
        ElementKind::ActionUsage => "action",
        ElementKind::ReferenceUsage => "ref",
        ElementKind::Type => "type",
        ElementKind::Classifier => "classifier",
        ElementKind::Class => "class",
        ElementKind::Structure => "struct",
        ElementKind::Association => "assoc",
        ElementKind::AssociationStructure => "assoc struct",
        ElementKind::DataType => "datatype",
        ElementKind::Metaclass => "metaclass",
        ElementKind::Behavior => "behavior",
        ElementKind::Function => "function",
        ElementKind::Predicate => "predicate",
        ElementKind::Interaction => "interaction",
        ElementKind::Multiplicity => "multiplicity",
        ElementKind::Feature => "feature",
        ElementKind::Step => "step",
        ElementKind::Expression => "expression",
        ElementKind::BooleanExpression => "boolean expression",
        ElementKind::Connector => "connector",
        ElementKind::BindingConnector => "binding connector",
        ElementKind::Invariant => "invariant",
        other => other.as_str(),
    }
}

fn rank_candidates_in_place(
    context: &CompletionContext,
    hints: &CompletionSemanticHints,
    candidates: &mut [CompletionCandidate],
) {
    for candidate in candidates {
        let prefix = context.prefix().to_lowercase();
        let label = candidate.label.to_lowercase();
        let starts_with_prefix = !prefix.is_empty() && label.starts_with(&prefix);
        let contains_prefix = !prefix.is_empty() && label.contains(&prefix);
        let mut tier = candidate.tier;
        let mut score = candidate.score
            + match (starts_with_prefix, contains_prefix) {
                (true, _) => 420,
                (_, true) => 45,
                _ => 0,
            };

        let kind_matches_context = match context {
            CompletionContext::TypeReference { expected_kinds, .. } => {
                entry_kind_matches(candidate.element_kind, expected_kinds)
            }
            CompletionContext::DeclarationModifier { .. } => candidate.label == "def",
            CompletionContext::BodyStatement { .. } | CompletionContext::TopLevelKeyword { .. } => {
                matches!(
                    candidate.item.kind,
                    Some(CompletionItemKindDto::Keyword) | Some(CompletionItemKindDto::Snippet)
                )
            }
            _ => false,
        };

        if kind_matches_context {
            tier = tier.max(TIER_CONTEXT_COMPATIBLE_SAME_SCOPE);
            score += 300;
        }
        if hints
            .preferred_names
            .iter()
            .any(|name| candidate.label == *name)
        {
            tier = tier.max(TIER_EXACT_SEMANTIC);
            score += 500;
        }
        if let Some(container_name) = hints.container_names.iter().find(|container_name| {
            candidate
                .item
                .detail
                .as_deref()
                .is_some_and(|detail| detail.contains(container_name.as_str()))
        }) {
            let _ = container_name;
            score += 120;
        }

        match context {
            CompletionContext::DeclarationModifier { .. } => score -= 140,
            CompletionContext::DeclarationName { .. } => score -= 40,
            CompletionContext::BodyStatement { .. } => score -= 20,
            CompletionContext::TopLevelKeyword { .. }
            | CompletionContext::General { .. }
            | CompletionContext::TypeReference { .. }
            | CompletionContext::QualifiedReference { .. }
            | CompletionContext::MemberReference { .. } => {}
        }

        if kind_matches_context && tier == TIER_GENERIC_SYMBOL {
            tier = TIER_WORKSPACE_COMPATIBLE;
        }
        if matches!(context, CompletionContext::TypeReference { .. }) && !kind_matches_context {
            tier = tier.min(TIER_GENERIC_SYMBOL);
            score -= 250;
        }

        if candidate.item.import.is_some() {
            tier = candidate.tier;
        }
        candidate.tier = tier;
        candidate.score = score;
    }
}

fn entry_kind_matches(kind: Option<ElementKind>, expected_kinds: &[ElementKind]) -> bool {
    kind.is_some_and(|kind| expected_kinds.contains(&kind))
}

fn dedupe_completion_candidates(candidates: Vec<CompletionCandidate>) -> Vec<CompletionCandidate> {
    let mut seen = HashSet::new();
    let mut deduped = Vec::new();
    for candidate in candidates {
        let detail = candidate.item.detail.as_deref().unwrap_or("");
        let description = candidate
            .item
            .label_details
            .as_ref()
            .and_then(|details| details.description.as_deref())
            .unwrap_or("");
        let key = format!("{}|{}|{}", candidate.label, detail, description);
        if seen.insert(key) {
            deduped.push(candidate);
        }
    }
    deduped
}

fn rank_completion_candidates(mut candidates: Vec<CompletionCandidate>) -> Vec<CompletionItemDto> {
    candidates.sort_by(|left, right| {
        right
            .tier
            .cmp(&left.tier)
            .then_with(|| right.score.cmp(&left.score))
            .then_with(|| left.source_rank.cmp(&right.source_rank))
            .then_with(|| left.label.cmp(&right.label))
    });

    candidates
        .into_iter()
        .enumerate()
        .map(|(idx, candidate)| {
            let mut item = candidate.item;
            item.sort_text = Some(format!(
                "{:04}_{:06}_{}",
                9999_i32.saturating_sub(candidate.tier),
                idx,
                candidate.label
            ));
            item
        })
        .collect()
}

#[cfg(test)]
mod library_label_tests {
    use super::library_label_under;
    use url::Url;

    #[test]
    fn a_library_is_named_by_its_managed_id_or_its_folder() {
        let roots = [
            "file:///data/spec42/kpar-libraries/domain/versions/0.10.0",
            "file:///data/spec42/kpar-libraries/renderings/versions/1.0.0",
            "file:///work/libs/My%20Parts",
        ]
        .map(|root| Url::parse(root).unwrap());
        let label = |document: &str| library_label_under(&roots, document);
        assert_eq!(
            label("file:///data/spec42/kpar-libraries/domain/versions/0.10.0/model/Elan8.sysml"),
            "Elan8 domain"
        );
        assert_eq!(
            label("file:///data/spec42/kpar-libraries/renderings/versions/1.0.0/Spec42ViewRenderings.sysml"),
            "Spec42 renderings"
        );
        assert_eq!(
            label("file:///work/libs/My%20Parts/Gears.sysml"),
            "My Parts"
        );
        assert_eq!(label("file:///elsewhere/Other.sysml"), "library");
        // A root names only the documents under it, not those of a folder sharing its prefix.
        assert_eq!(
            label("file:///work/libs/My%20Parts2/Gears.sysml"),
            "library"
        );
    }
}
