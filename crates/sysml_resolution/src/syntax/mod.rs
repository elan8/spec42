//! Syntax-fidelity answers published by the parser authority.
//!
//! This crate is the only one that may name the parser, because it is the one that lowers the AST
//! to the semantic graph. Consumers that legitimately need a *syntactic* answer -- what packages a
//! file declares, where a token sits -- get it from here as plain data rather than by parsing the
//! same text a second time against an AST they would have to keep in step with the parser.
//!
//! Nothing here returns a parser type. That is what makes the boundary structural: a crate with no
//! parser dependency cannot name `ParsedDocument`, so it cannot hold one, cache one, or walk one.
//!
//! [`SyntaxAuthority`] is the one place a document is parsed; [`ParsedSource`] is the memoised
//! handle every syntax query and the semantic build share.

use sysml_v2_parser::ast::{NamespaceName, QualifiedIdentification};
use sysml_v2_parser::{ParsedDocument, RootElement};

mod keywords;
mod parsed;

pub use keywords::{is_reserved_keyword, reserved_keywords, RESERVED_KEYWORDS};
pub(crate) use parsed::parser_name_language;
pub use parsed::{ParsedSource, PreparedSyntax, SyntaxAuthority};

/// Stack reservation for every thread that may parse a document.
///
/// The parser grows the stack (`stacker::maybe_grow`) when little of it remains at a brace body or
/// body member, and releases the new segment when that body or member ends. A default 2 MiB worker
/// thread leaves little headroom before that, so nested members can each map and unmap a segment.
/// A reservation this size keeps a normal document on its thread's own stack. On Windows and Unix
/// the reservation is address space only; pages are committed as they are touched.
pub const PARSER_THREAD_STACK_SIZE: usize = 16 * 1024 * 1024;

/// Install the process-wide Rayon pool with [`PARSER_THREAD_STACK_SIZE`] stacks.
///
/// Call once at process start, before any parallel work. Thread count and `RAYON_NUM_THREADS`
/// handling are Rayon's defaults. Fails if the global pool was already initialised, or if its
/// threads could not start. In the second case Rayon has no global pool and any later parallel work
/// panics, so a host must not continue.
pub fn install_parser_worker_pool() -> Result<(), rayon::ThreadPoolBuildError> {
    rayon::ThreadPoolBuilder::new()
        .stack_size(PARSER_THREAD_STACK_SIZE)
        .build_global()
}

fn top_level_package_names(document: &ParsedDocument) -> Vec<String> {
    document
        .elements
        .iter()
        .filter_map(|element| match &element.value {
            RootElement::Package(package) => declaration_name(document, &package.identification),
            RootElement::LibraryPackage(package) => {
                declaration_name(document, &package.identification)
            }
            _ => None,
        })
        .collect()
}

fn declaration_name(
    document: &ParsedDocument,
    identification: &QualifiedIdentification,
) -> Option<String> {
    match identification.name.as_ref()? {
        NamespaceName::Simple(name) => document
            .decoded_declaration_name(*name)
            .map(|name| name.into_owned()),
        NamespaceName::Qualified(name) => document
            .qualified_declaration_name(*name)
            .map(|view| view.authored_text().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> ParsedSource {
        SyntaxAuthority::new().parse_text(text)
    }

    #[test]
    fn reports_simple_and_qualified_package_names() {
        assert_eq!(
            parse("package P { }").top_level_package_names(),
            vec!["P".to_string()]
        );
        assert_eq!(
            parse("package A::B { }").top_level_package_names(),
            vec!["A::B".to_string()],
            "a qualified declaration name is arena-backed and must still render"
        );
        assert_eq!(
            parse("library package L { }").top_level_package_names(),
            vec!["L".to_string()]
        );
    }

    #[test]
    fn a_source_that_does_not_parse_is_not_clean() {
        let parsed = parse("package P { @@@ ");
        assert!(!parsed.is_clean());
        assert!(parsed.first_error().is_some());
    }

    #[test]
    fn nested_views_have_outline_folding_and_token_roles() {
        let source = "package App {\n  view def Document {\n    view overview : Domain::Overview, Other::Overview {\n      view detail : Domain::Detail;\n    }\n  }\n  view document {\n    view section;\n  }\n}";
        let parsed = parse(source);
        assert!(parsed.is_clean());

        let outline = parsed.outline();
        let definition = &outline[0].children[0];
        assert_eq!(definition.name, "Document");
        let overview = &definition.children[0];
        assert_eq!(overview.name, "overview");
        assert_eq!(overview.children[0].name, "detail");
        assert_eq!(outline[0].children[1].children[0].name, "section");
        assert!(definition.body_range.is_some());
        assert!(overview.body_range.is_some());
        assert_eq!(parsed.declaration_at(3).unwrap().name, "detail");
        assert!(parsed
            .folding_regions()
            .iter()
            .any(|region| region.start_line == 2));

        let roles = parsed.token_roles();
        let has_role = |line: u32, text: &str, role: SyntaxRole| {
            let line_text = source.lines().nth(line as usize).unwrap();
            let start = line_text.find(text).unwrap() as u32;
            roles.iter().any(|(range, candidate)| {
                *candidate == role && range.start_line == line && range.start_character == start
            })
        };
        assert!(has_role(2, "overview", SyntaxRole::Property));
        assert!(has_role(2, "Domain::Overview", SyntaxRole::Type));
        assert!(has_role(2, "Other::Overview", SyntaxRole::Type));
        assert!(has_role(3, "detail", SyntaxRole::Property));
        assert!(has_role(3, "Domain::Detail", SyntaxRole::Type));
    }

    #[test]
    fn parser_284_typing_lists_and_state_action_bodies_keep_token_roles() {
        let source = "package P {\n  part def Container {\n    item cargo : A, B;\n  }\n  state def S {\n    entry action named : A, B {\n      item inner : A, B;\n    }\n  }\n}";
        let parsed = parse(source);
        assert!(parsed.is_clean());
        let roles = parsed.token_roles();
        for line in [2, 5, 6] {
            let actual: Vec<_> = roles
                .iter()
                .filter(|(range, role)| range.start_line == line && *role == SyntaxRole::Type)
                .map(|(range, _)| (range.start_character, range.end_character))
                .collect();
            let text = source.lines().nth(line as usize).unwrap();
            let expected: Vec<_> = ["A", "B"]
                .into_iter()
                .map(|name| {
                    let start = text.find(name).unwrap() as u32;
                    (start, start + 1)
                })
                .collect();
            assert_eq!(actual, expected, "typing tokens on line {line}");
        }
        // A state action names a usage, like a plain `action named : A;` (spec42 #356).
        let named = source.lines().nth(5).unwrap().find("named").unwrap() as u32;
        assert!(roles
            .iter()
            .any(|(range, role)| *role == SyntaxRole::Property
                && range.start_line == 5
                && range.start_character == named
                && range.end_character == named + 5));
    }

    #[test]
    fn a_single_expression_is_exactly_one_value_and_nothing_else() {
        let check = |text: &str| {
            is_single_expression(
                &parse(&format!("{EXPRESSION_PROBE_PREFIX}{text};")),
                text.len(),
            )
        };
        for text in [
            "42",
            "true",
            "2 * span + 1",
            "1500 [kg]",
            "\"a; b\"",
            "(1) + (2)",
        ] {
            assert!(check(text), "{text} is one expression");
        }
        for text in [
            "",
            "23; attribute a",
            "1; satisfy r by p",
            "1 { }",
            "1) ; attribute a = (2",
            "1 +",
        ] {
            assert!(!check(text), "{text} is not one expression");
        }
    }

    #[test]
    fn file_imports_publish_the_literal_and_its_exact_range() {
        let parsed = parse("private import 'file:///tmp/model.sysml';\n");
        let imports = parsed.imports();
        let target = imports[0].file_target.expect("file target");
        assert_eq!(target.value, "file:///tmp/model.sysml");
        assert_eq!(target.range.start_line, 0);
        assert_eq!(target.range.start_character, 16);
        assert_eq!(target.range.end_character, 39);
    }
}

mod token_ranges;
mod token_util;

use serde::{Deserialize, Serialize};

impl ParsedSource {
    /// The document outline, as the grammar sees it.
    pub fn outline(&self) -> Vec<SyntaxOutlineNode> {
        self.outline_nodes().to_vec()
    }

    /// The outline, borrowed from this revision, which builds it once.
    fn outline_nodes(&self) -> &[SyntaxOutlineNode] {
        self.memoised_outline(|parsed| parsed.project_outline().into_boxed_slice())
    }

    fn project_outline(&self) -> Vec<SyntaxOutlineNode> {
        fn project(
            parsed: &ParsedSource,
            mut node: SyntaxOutlineNode,
        ) -> Option<SyntaxOutlineNode> {
            node.range = parsed.positions().syntax_range(node.range)?;
            node.selection_range = parsed.positions().syntax_range(node.selection_range)?;
            node.head_range = parsed.positions().syntax_range(node.head_range)?;
            node.body_range = node
                .body_range
                .and_then(|range| parsed.positions().syntax_range(range));
            node.children = node
                .children
                .into_iter()
                .filter_map(|child| project(parsed, child))
                .collect();
            Some(node)
        }
        outline::document_outline(self.inner())
            .into_iter()
            .filter_map(|node| project(self, node))
            .collect()
    }

    /// The innermost declaration whose extent covers `line` (zero-based), if any.
    ///
    /// The question "what am I inside" asked of the grammar, so a host never has to find the
    /// declaration header by scanning back up the text for a keyword.
    pub fn declaration_at(&self, line: u32) -> Option<SyntaxOutlineNode> {
        self.enclosing_declarations(line).pop()
    }

    /// The outline node of the declaration whose whole extent starts exactly at `start`: how a
    /// semantic declaration's authored span names its syntax.
    pub fn declaration_starting_at(&self, start: crate::TextPosition) -> Option<SyntaxOutlineNode> {
        fn find(
            nodes: &[SyntaxOutlineNode],
            start: crate::TextPosition,
        ) -> Option<&SyntaxOutlineNode> {
            nodes.iter().find_map(|node| {
                if (node.range.start_line, node.range.start_character)
                    == (start.line, start.character)
                {
                    Some(node)
                } else {
                    find(&node.children, start)
                }
            })
        }
        find(self.outline_nodes(), start).cloned()
    }

    /// Every declaration whose extent covers `line`, outermost first.
    pub fn enclosing_declarations(&self, line: u32) -> Vec<SyntaxOutlineNode> {
        fn descend(nodes: &[SyntaxOutlineNode], line: u32, out: &mut Vec<SyntaxOutlineNode>) {
            for node in nodes {
                if node.contains_line(line) {
                    out.push(SyntaxOutlineNode {
                        children: Vec::new(),
                        ..node.clone()
                    });
                    descend(&node.children, line, out);
                    return;
                }
            }
        }
        let mut out = Vec::new();
        descend(self.outline_nodes(), line, &mut out);
        out
    }

    /// Multi-line regions an editor may fold.
    pub fn folding_regions(&self) -> Vec<SyntaxFoldingRegion> {
        outline::folding_regions(self.inner())
    }

    /// Every span the grammar gives a role, in source order.
    pub fn token_roles(&self) -> Vec<(SyntaxRange, SyntaxRole)> {
        token_ranges::semantic_token_roles(self.inner(), self.source())
            .into_iter()
            .filter_map(|(range, role)| Some((self.positions().syntax_range(range)?, role)))
            .collect()
    }

    /// The declared names of every top-level package.
    pub fn top_level_package_names(&self) -> Vec<String> {
        top_level_package_names(self.inner())
    }

    /// The declared names of every package, nested ones included, as qualified names.
    pub fn declared_package_names(&self) -> std::collections::HashSet<String> {
        closure_targets::declared_packages_from_parsed(self.inner())
    }

    /// Whether the source has root members or imports and no package, library
    /// package, or namespace wrapper. That is the shape a wrap-in-package edit
    /// should offer; a bare `part def` is a `RootElement::Member`, not an
    /// anonymous package.
    pub fn has_unwrapped_root_members(&self) -> bool {
        has_unwrapped_root_members_in(self.inner())
    }

    /// The token under a cursor position, with the role the grammar gives it.
    ///
    /// One rule for what continues an identifier, and one place that knows `::` is part of a
    /// qualified name — rather than a copy per host, each slightly different.
    pub fn token_at(&self, line: u32, character: u32) -> Option<SyntaxToken<'_>> {
        let offset = self
            .positions()
            .offset(crate::TextPosition::new(line, character))?;
        if !cursor::is_code_at(self.source(), offset) {
            return None;
        }
        cursor::token_at(self.source(), &self.token_roles(), line, character)
    }

    /// The value-with-unit literal the cursor is inside, such as `10 [kg]`.
    ///
    /// The pinned grammar keeps no node for the unit suffix, so this is a lexical answer — but a
    /// lexical answer the authority owns, next to the fact that a source uses unit literals at
    /// all.
    pub fn unit_literal_at(&self, line: u32, character: u32) -> Option<SyntaxUnitLiteral<'_>> {
        let offset = self
            .positions()
            .offset(crate::TextPosition::new(line, character))?;
        if !cursor::is_code_at(self.source(), offset) {
            return None;
        }
        cursor::unit_literal_at(self.source(), line, character)
    }

    /// The `<shortName>` written in a declaration header between `start` and the declared name at
    /// `name`: the whole `<...>` token and the name inside it. `None` when no short name is
    /// written there.
    ///
    /// The grammar keeps the short name's token span, but not on every declaration production
    /// this crate lowers, so this is the authority's lexical answer over the header it does know.
    pub fn short_name_before(
        &self,
        start: crate::TextPosition,
        name: crate::TextPosition,
    ) -> Option<(crate::TextRange, crate::TextRange)> {
        let positions = self.positions();
        let (start, end) = (positions.offset(start)?, positions.offset(name)?);
        let header = self.source().get(start..end)?;
        let close = header.trim_end().strip_suffix('>')?.len();
        let open = header[..close].rfind('<')?;
        let (open, close) = (start + open, start + close);
        if !cursor::is_code_at(self.source(), open) {
            return None;
        }
        let inner = &self.source()[open + 1..close];
        let name_start = open + 1 + (inner.len() - inner.trim_start().len());
        let name_end = open + 1 + inner.trim_end().len();
        let range = |from, to| {
            Some(crate::TextRange::new(
                positions.position(from)?,
                positions.position(to)?,
            ))
        };
        (name_start < name_end).then_some(())?;
        Some((range(open, close + 1)?, range(name_start, name_end)?))
    }

    /// Every whole-word occurrence of `name` in code, comments and string literals excluded.
    pub fn occurrences_of(&self, name: &str) -> Vec<SyntaxRange> {
        cursor::occurrences_of(self.source(), name)
    }

    /// Short names recovered from declaration-shaped syntax, for search-only indexing of a
    /// document that was deliberately excluded from semantic publication.
    ///
    /// These are parser-recovery facts, never resolved symbols. The explicit provenance prevents
    /// a consumer from presenting a partial recovered tree as settled model meaning.
    pub fn recovered_short_names(&self) -> Vec<RecoveredShortName<'_>> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (line_index, line) in self.source().lines().enumerate() {
            let mut cursor = 0;
            while let Some(open_offset) = line[cursor..].find('<') {
                let start = cursor + open_offset + 1;
                let Some(close_offset) = line[start..].find('>') else {
                    break;
                };
                let end = start + close_offset;
                cursor = end + 1;
                let name = &line[start..end];
                let valid = name
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
                    && name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '\'' | '-'));
                if !valid || seen.contains(name) {
                    continue;
                }
                let start_character = line[..start].encode_utf16().count() as u32;
                let expected = SyntaxRange {
                    start_line: line_index as u32,
                    start_character,
                    end_line: line_index as u32,
                    end_character: start_character + name.encode_utf16().count() as u32,
                };
                // The token query excludes comments and string literals. Recovery scanning stays
                // beside the parser and cannot turn presentation text into a search fact.
                if !self.occurrences_of(name).contains(&expected) {
                    continue;
                }
                out.push(RecoveredShortName {
                    name,
                    declaration_name: None,
                    range: expected,
                    provenance: SyntaxRecoveryProvenance::ParserRecovery,
                });
                seen.insert(name);
            }
        }
        out
    }

    /// Every `import` the source writes, in source order, with its range and owning package.
    pub fn imports(&self) -> Vec<SyntaxImport<'_>> {
        imports::imports(self.inner())
            .into_iter()
            .filter_map(|mut import| {
                import.range = self.positions().syntax_range(import.range)?;
                import.target_range = self.positions().syntax_range(import.target_range)?;
                if let Some(target) = &mut import.file_target {
                    target.range = self.positions().syntax_range(target.range)?;
                }
                Some(import)
            })
            .collect()
    }

    /// Every type a declaration in this source names, in source order.
    pub fn type_references(&self) -> Vec<String> {
        closure_targets::type_reference_targets(self.inner())
    }

    /// The distinct namespaces this source reaches into: the first segment of every import target
    /// and every type reference it names.
    ///
    /// What "does this source use the standard library" reduces to, asked of the grammar instead
    /// of by looking for package names in the file's bytes -- where a name in a comment, a string
    /// or a longer identifier answered yes.
    pub fn referenced_namespace_roots(&self) -> std::collections::BTreeSet<String> {
        self.imports()
            .into_iter()
            .filter_map(|import| imports::namespace_root(import.target).map(str::to_string))
            .chain(
                self.type_references()
                    .iter()
                    .filter_map(|name| imports::namespace_root(name).map(str::to_string)),
            )
            .collect()
    }

    /// Everything library-closure resolution needs about this source, from one parsed tree.
    pub fn closure_facts(&self) -> SyntaxClosureFacts {
        closure_targets::closure_facts(self.inner())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxRecoveryProvenance {
    ParserRecovery,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredShortName<'a> {
    pub name: &'a str,
    pub declaration_name: Option<&'a str>,
    pub range: SyntaxRange,
    pub provenance: SyntaxRecoveryProvenance,
}

/// What library-closure resolution asks of a source, answered from one parsed tree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyntaxClosureFacts {
    /// Every package declared, nested ones included, as qualified names.
    pub declared_packages: std::collections::HashSet<String>,
    /// Every import target authored, in source order, with its `::*`/`::**` shape suffix.
    pub import_targets: Vec<String>,
    /// Every type a declaration names, in source order.
    pub type_reference_targets: Vec<String>,
    /// The same two lists, per declared package.
    pub packages: Vec<PackageTargets>,
    /// Whether the source declares a measurement unit: an attribute with a `<short>` name typed
    /// by a `…Unit`. Unit catalogues are admitted to a closure whether or not they are imported.
    pub declares_unit_definitions: bool,
    /// Whether the source contains a value-with-unit literal such as `10 [kg]`.
    pub uses_unit_literals: bool,
}

/// The parser's AST schema version, committed into every cache key that stores a document.
pub const SYNTAX_AST_VERSION: u32 = sysml_v2_parser::PARSE_AST_VERSION;

/// One parser diagnostic, in neutral terms.
///
/// A structural mirror rather than a re-export: the reporting policy that consumes it lives in
/// `sysml_diagnostics`, and it must not depend on the parser's own error type to say what it saw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntaxDiagnostic {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_range: Option<SyntaxRange>,
    pub severity: SyntaxDiagnosticSeverity,
    pub category: SyntaxDiagnosticCategory,
    pub message: String,
    pub code: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub offset: Option<usize>,
    pub length: Option<usize>,
    pub expected: Option<String>,
    pub found: Option<String>,
    pub suggestion: Option<String>,
    pub is_cascade: Option<bool>,
}

impl SyntaxDiagnostic {
    /// The zero-based UTF-16 range this diagnostic points at, when it carries a position.
    ///
    /// One owner for the 1-based-to-0-based conversion, so no consumer has to remember which
    /// convention the parser reports in.
    pub fn range(&self) -> Option<SyntaxRange> {
        self.source_range
    }

    pub(super) fn from_parse_error(error: &sysml_v2_parser::ParseError) -> Self {
        Self {
            source_range: error
                .line
                .zip(error.column)
                .map(|(line, column)| SyntaxRange {
                    start_line: line.saturating_sub(1),
                    start_character: (column as u32).saturating_sub(1),
                    end_line: line.saturating_sub(1),
                    end_character: (column as u32).saturating_sub(1)
                        + error.length.unwrap_or(0) as u32,
                }),
            severity: match error.severity {
                Some(sysml_v2_parser::DiagnosticSeverity::Warning) => {
                    SyntaxDiagnosticSeverity::Warning
                }
                _ => SyntaxDiagnosticSeverity::Error,
            },
            category: match error.category {
                Some(sysml_v2_parser::DiagnosticCategory::UnsupportedGrammarForm) => {
                    SyntaxDiagnosticCategory::UnsupportedGrammarForm
                }
                Some(sysml_v2_parser::DiagnosticCategory::UnresolvedSymbol) => {
                    SyntaxDiagnosticCategory::UnresolvedSymbol
                }
                _ => SyntaxDiagnosticCategory::ParseError,
            },
            message: error.message.clone(),
            code: error.code.clone(),
            line: error.line,
            column: error.column.map(|column| column as u32),
            offset: error.offset,
            length: error.length,
            expected: error.expected.clone(),
            found: error.found.clone(),
            suggestion: error.suggestion.clone(),
            is_cascade: error.is_cascade,
        }
    }
}

/// How severe a parser diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyntaxDiagnosticSeverity {
    Error,
    Warning,
}

/// What kind of thing a parser diagnostic reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyntaxDiagnosticCategory {
    ParseError,
    UnsupportedGrammarForm,
    UnresolvedSymbol,
    /// The parser failed outright; the document carries an empty tree.
    ParserFailure,
}

/// A zero-based source range, in the LSP convention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntaxRange {
    pub start_line: u32,
    pub start_character: u32,
    pub end_line: u32,
    pub end_character: u32,
}

/// What a span *is*, in OMG terms -- not how an editor should paint it.
///
/// The authority owns traversal and node identification because both are the pinned grammar's
/// business. Which highlight index each role maps to is presentation policy and stays in
/// `sysml_tokens`, so this enum deliberately names elements rather than colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxRole {
    /// A package, library package, namespace, or import target.
    Namespace,
    /// A definition that denotes a classifier.
    Class,
    /// A reference to a type.
    Type,
    /// A named feature, member, parameter, or end.
    Property,
    /// An interface definition or usage.
    Interface,
    /// A calculation or expression definition.
    Function,
}

mod closure_targets;
mod cursor;
mod imports;
mod outline;
mod type_slot;

pub use closure_targets::PackageTargets;
pub use cursor::{SyntaxToken, SyntaxUnitLiteral};
pub use sysml_contract::{ImportScope, SyntaxOutlineKind};
pub use type_slot::{type_slot_before, SyntaxTypeRelation, SyntaxTypeSlot};

/// One `import` as authored: what it names, what it admits, where it is written, and which
/// package owns it.
///
/// The range covers the whole statement, so a host that wants to link or fold an import never has
/// to find it by looking for the keyword in the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxImport<'p> {
    /// The qualified name the import targets, without the shape suffix: a slice of the parsed
    /// source, not a copy.
    pub target: &'p str,
    pub scope: ImportScope,
    pub range: SyntaxRange,
    /// Exact authored reference, excluding the import keyword and shape suffix.
    pub target_range: SyntaxRange,
    /// A file-URI literal target and its exact authored range, when this import names one.
    pub file_target: Option<SyntaxFileImport<'p>>,
    /// The qualified name of the package the import is written in, if any.
    pub owner_package: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyntaxFileImport<'p> {
    pub value: &'p str,
    pub range: SyntaxRange,
}

impl SyntaxImport<'_> {
    /// The import as authored, target and shape suffix together.
    pub fn authored_target(&self) -> String {
        format!("{}{}", self.target, self.scope.suffix())
    }
}

/// One node of a document outline, as the grammar sees it.
///
/// `kind` names the declaration production ([`SyntaxOutlineKind`]), not an editor symbol
/// category: mapping it to an LSP `SymbolKind` is presentation policy and stays with the host
/// adapter, which matches on the enum rather than comparing the authored keyword.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxOutlineNode {
    pub name: String,
    /// The `< ... >` short name, when one was authored.
    pub short_name: Option<String>,
    pub kind: SyntaxOutlineKind,
    /// The type this declaration is typed by or specializes, as authored.
    pub typed_by: Option<String>,
    /// The whole declaration, header and body.
    pub range: SyntaxRange,
    pub selection_range: SyntaxRange,
    /// The declaration header alone: everything before the `{`, or the whole declaration when it
    /// was written with the `;` form. What a host prints as the declaration's signature.
    pub head_range: SyntaxRange,
    /// The braced body, `{` to `}`, when the declaration has one.
    pub body_range: Option<SyntaxRange>,
    /// Whether a case declaration's body contains an authored subject member.
    pub has_case_subject: bool,
    pub children: Vec<SyntaxOutlineNode>,
}

impl SyntaxOutlineNode {
    /// The authored simple type name, when the type reference is not qualified.
    pub fn simple_typed_by(&self) -> Option<&str> {
        let target = self.typed_by.as_deref()?;
        (!target.contains("::")).then(|| target.trim_start_matches('~'))
    }
}

impl SyntaxOutlineNode {
    /// A node with no name, no typing and no body: the defaults a construction site fills in.
    pub(super) fn bare(range: SyntaxRange) -> Self {
        Self {
            name: String::new(),
            short_name: None,
            kind: SyntaxOutlineKind::Package,
            typed_by: None,
            range,
            selection_range: range,
            head_range: range,
            body_range: None,
            has_case_subject: false,
            children: Vec::new(),
        }
    }

    /// Whether `line` (zero-based) falls inside this declaration.
    pub fn contains_line(&self, line: u32) -> bool {
        self.range.start_line <= line && line <= self.range.end_line
    }
}

/// A multi-line region an editor may fold, named by what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxFoldingRegion {
    pub start_line: u32,
    pub end_line: u32,
    pub kind: Option<SyntaxFoldingKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxFoldingKind {
    Region,
    Comment,
    Imports,
}

/// Whether the document has loose top-level members or imports and no wrapper.
///
/// The shape a "wrap in package" code action needs, asked as a question about the grammar rather
/// than answered by a second AST walk in the host.
fn has_unwrapped_root_members_in(document: &ParsedDocument) -> bool {
    let mut saw_wrapper = false;
    let mut saw_loose = false;
    for node in &document.elements {
        match &node.value {
            RootElement::Package(_)
            | RootElement::LibraryPackage(_)
            | RootElement::Namespace(_) => {
                saw_wrapper = true;
            }
            RootElement::Member(_) | RootElement::Import(_) => {
                saw_loose = true;
            }
        }
    }
    saw_loose && !saw_wrapper
}

/// The declaration an expression is parsed inside to check it; see [`is_single_expression`].
pub const EXPRESSION_PROBE_PREFIX: &str = "attribute probe = ";

/// Whether `probe`, the parse of [`EXPRESSION_PROBE_PREFIX`] followed by `expression_len` bytes of
/// text and a `;`, holds that text as exactly one value expression: one attribute with no body,
/// whose value covers the whole text. Text that closes the declaration early, adds a member or a
/// body, or leaves anything outside the expression is not one expression.
pub fn is_single_expression(probe: &ParsedSource, expression_len: usize) -> bool {
    use sysml_v2_parser::ast::{Body, PackageBodyElement};
    if !probe.is_clean() {
        return false;
    }
    let [element] = probe.inner().root.elements.as_slice() else {
        return false;
    };
    let RootElement::Member(member) = &element.value else {
        return false;
    };
    let PackageBodyElement::AttributeUsage(attribute) = &member.value else {
        return false;
    };
    let Some(value) = &attribute.value.value else {
        return false;
    };
    let span = value.value.expression.span;
    matches!(attribute.value.body, Body::Semicolon { .. })
        && span.offset == EXPRESSION_PROBE_PREFIX.len()
        && span.len == expression_len
}

/// Whether reformatting `source` into `candidate` provably preserves what the parser sees.
///
/// Two ways to be safe: both parse cleanly and yield the same tree modulo span movement, or
/// neither parses cleanly and both recover identically with the same diagnostics. Anything else
/// is unproven and the caller must leave the source alone.
pub fn reformatting_preserves_meaning_of(source: &ParsedSource, candidate: &ParsedSource) -> bool {
    if source.is_clean() {
        candidate.is_clean() && source.same_tree_as(candidate)
    } else {
        !candidate.is_clean()
            && source.same_tree_as(candidate)
            && recovery_signature(source.errors()) == recovery_signature(candidate.errors())
    }
}

fn recovery_signature(errors: &[sysml_v2_parser::ParseError]) -> Vec<String> {
    errors
        .iter()
        .map(|error| {
            format!(
                "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
                error.category,
                error.severity,
                error.code,
                error.message,
                error.expected,
                error.found,
                error.suggestion,
            )
        })
        .collect()
}

#[cfg(test)]
mod outline_query_tests {
    use super::*;

    fn parse(text: &str) -> ParsedSource {
        SyntaxAuthority::new().parse_text(text)
    }

    #[test]
    fn an_outline_node_reports_its_whole_extent_head_and_body() {
        let parsed = parse("package Demo {\n  part def Rover :> Base {\n    part wheel;\n  }\n}");
        let outline = parsed.outline();
        let package = &outline[0];
        assert_eq!((package.range.start_line, package.range.end_line), (0, 4));
        assert_eq!(
            (package.head_range.start_line, package.head_range.end_line),
            (0, 0),
            "the head stops at the opening brace"
        );
        let body = package.body_range.expect("braced body");
        assert_eq!((body.start_line, body.end_line), (0, 4));

        let rover = &package.children[0];
        assert_eq!(rover.kind, SyntaxOutlineKind::PartDef);
        assert_eq!(rover.typed_by.as_deref(), Some("Base"));
    }

    #[test]
    fn enclosing_declarations_run_outermost_first() {
        let parsed = parse("package Demo {\n  part def Rover {\n    part wheel;\n  }\n}");
        let enclosing = parsed.enclosing_declarations(2);
        let kinds: Vec<_> = enclosing.iter().map(|node| node.kind).collect();
        assert_eq!(
            kinds,
            vec![SyntaxOutlineKind::Package, SyntaxOutlineKind::PartDef]
        );
        assert_eq!(
            parsed.declaration_at(2).map(|node| node.kind),
            Some(SyntaxOutlineKind::PartDef),
            "the innermost declaration is the one the cursor is in"
        );
        assert!(parsed.declaration_at(99).is_none());
    }

    #[test]
    fn recovered_short_names_have_explicit_provenance_and_exact_ranges() {
        let parsed = parse("package Demo {\n  action <s> act;\n}\n@@@");
        assert!(!parsed.is_clean(), "fixture must exercise parser recovery");
        let names = parsed.recovered_short_names();
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].name, "s");
        assert_eq!(names[0].declaration_name, None);
        assert_eq!(
            names[0].provenance,
            SyntaxRecoveryProvenance::ParserRecovery
        );
        assert_eq!(names[0].range.start_line, 1);
        assert_eq!(names[0].range.start_character, 10);
        assert_eq!(names[0].range.end_character, 11);
    }

    #[test]
    fn angle_brackets_in_recovery_text_are_not_short_name_facts() {
        let parsed = parse("package Demo { // <comment>\n}\n@@@");
        assert!(!parsed.is_clean());
        assert!(parsed.recovered_short_names().is_empty());
    }

    #[test]
    fn a_bare_part_def_is_an_unwrapped_root_member() {
        let parsed = parse("part def X { }");
        assert!(parsed.is_clean());
        assert!(parsed.has_unwrapped_root_members());
    }

    #[test]
    fn a_named_package_is_not_an_unwrapped_root_member() {
        let parsed = parse("package P { part def X { } }");
        assert!(parsed.is_clean());
        assert!(!parsed.has_unwrapped_root_members());
    }

    #[test]
    fn a_named_package_beside_a_loose_member_is_already_wrapped() {
        let parsed = parse("package P { }\npart def X { }");
        assert!(parsed.is_clean());
        assert!(!parsed.has_unwrapped_root_members());
    }
}
