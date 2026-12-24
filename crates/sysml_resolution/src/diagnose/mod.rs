//! Phase 8: diagnostics, decided from the assembled model and nowhere else.

use crate::check::DocumentCheckBuckets;
use crate::diagnostics::UNCODED_PARSE_ERROR;
use crate::lower::facts::UnsupportedFamily;
use crate::lower::storage::ParsedSources;
use crate::model::resolver::SemanticModel;
use crate::model::resolver::RELATED_AMBIGUOUS_CANDIDATE;
use crate::model::span::document_range;
use crate::model::span::identifier_character;
use crate::model::AuthoredReferenceId;
use crate::model::DocumentIdx;
use crate::model::ReferenceKind;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionStatus;
use crate::Diagnostic;
use crate::DiagnosticCategory;
use crate::DiagnosticCode;
use crate::DiagnosticLocation;
use crate::DiagnosticOrigin;
use crate::DiagnosticSeverity;
use crate::TextPosition;
use crate::TextRange;
use sysml_v2_parser::ParseError;
use sysml_v2_parser::ParsedDocument;

/// The note attached to the non-public member a qualified name failed to reach.
const RELATED_HIDDEN_MEMBER: &str = "Non-public member the qualified name names.";

impl<D> SemanticModel<D> {
    /// One diagnostic derivation for reporting and source-linked projections, including libraries
    /// omitted from the reporting scope. Its public view carries handles and static code vocabulary.
    pub(crate) fn unsupported_construct_fact(
        &self,
        record: &crate::lower::facts::UnsupportedRecord,
    ) -> Result<crate::UnsupportedConstruct, ResolutionError> {
        Ok(crate::UnsupportedConstruct {
            document: crate::DocumentId::from_index(record.document.index())
                .ok_or(ResolutionError::Capacity)?,
            range: document_range(&self.storage, record.document, &record.span)?,
            code: unsupported_construct_code(record.family),
        })
    }
    /// The non-public segment that made an unresolved qualified name fail: the path resolves once
    /// visibility is ignored, and a namespace it passes through does not own that segment publicly
    /// (KerML 8.2.3.5.3).
    fn hidden_qualified_segment(
        &self,
        reference: &crate::lower::facts::AuthoredReference,
    ) -> Result<Option<(crate::model::DeclarationId, &'static str)>, ResolutionError> {
        let path = self.authored_path(reference.path);
        let segments = path
            .split("::")
            .filter(|segment| !segment.is_empty())
            .count();
        if segments < 2 {
            return Ok(None);
        }
        let source = self
            .storage
            .declaration(reference.source)
            .ok_or(ResolutionError::InvalidStorage)?;
        let [target] = self.resolve_qualifier_scopes(source.owner, &path)?[..] else {
            return Ok(None);
        };
        let mut segment = target;
        for _ in 1..segments {
            let Some(owner) = self.storage.declaration(segment).and_then(|d| d.owner) else {
                break;
            };
            match self
                .memberships
                .get(segment)
                .map(|membership| membership.visibility)
            {
                Some(crate::resolve::names::EffectiveVisibility::Private) => {
                    return Ok(Some((segment, "private")))
                }
                Some(crate::resolve::names::EffectiveVisibility::Protected) => {
                    return Ok(Some((segment, "protected")))
                }
                Some(crate::resolve::names::EffectiveVisibility::Public) | None => {}
            }
            segment = owner;
        }
        Ok(None)
    }

    /// Every diagnostic this publication settled, as facts rather than rendered text.
    ///
    /// Derived once while the model is sealed, for the same reason the other indexes are: a query
    /// against a settled publication reads a fact instead of recomputing one, and a storage
    /// inconsistency fails the build rather than surfacing later as a silently missing diagnostic.
    ///
    /// Only workspace-authored documents contribute. Library sources take part in the same
    /// semantic system, but their own diagnostics are not the authoring surface, and this also
    /// keeps the barrier's cost proportional to the workspace rather than to the library.
    pub(crate) fn derive_diagnostics(
        &self,
        sources: &ParsedSources,
        reported: &[Box<str>],
        standard_library_availability: sysml_contract::StandardLibraryAvailability,
        schedule: crate::pipeline::schedule::BuildSchedule,
    ) -> Result<DerivedDiagnostics, ResolutionError>
    where
        D: Sync,
    {
        let mut diagnostics = Vec::new();
        let mut by_document = vec![(0u32, 0u32); self.storage.documents.len()];
        let mut namespace_checks = std::time::Duration::ZERO;
        // Built once, then sliced per document. Every rule below asks "what did this document
        // declare", and answering that by scanning every declaration each time made the barrier
        // quadratic in the admitted corpus -- invisible while only workspace documents were
        // derived, and the reason a library's own documents could not be.
        let declarations_by_document = self.declarations_by_document()?;
        let duplicate_root_packages = self.duplicate_root_packages()?;
        let mut unsupported_by_document = vec![Vec::new(); self.storage.documents.len()];
        for record in &self.storage.unsupported {
            unsupported_by_document
                .get_mut(record.document.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push(record);
        }
        let mut references_by_document = vec![Vec::new(); self.storage.documents.len()];
        let mut feature_ref_operands_by_document = vec![Vec::new(); self.storage.documents.len()];
        let mut conjugated_declarations = std::collections::BTreeSet::new();
        let mut named_arg_parameters = std::collections::BTreeMap::new();
        for (index, reference) in self.storage.references.iter().enumerate() {
            let source = self
                .storage
                .declaration(reference.source)
                .ok_or(ResolutionError::InvalidStorage)?;
            let reference_id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            references_by_document
                .get_mut(source.document.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push((reference_id, reference));
            if reference.kind == ReferenceKind::ExpressionOperand
                && reference.flags.operand_role
                    == Some(crate::lower::facts::ExpressionOperandRole::FeatureReference)
            {
                feature_ref_operands_by_document
                    .get_mut(reference.target.document.index())
                    .ok_or(ResolutionError::InvalidStorage)?
                    .push((reference_id, reference));
            }
            if reference.kind == ReferenceKind::Conjugation
                && matches!(
                    self.resolution.outcome(reference_id),
                    Some(ResolutionStatus::Resolved(_))
                )
            {
                conjugated_declarations.insert(reference.source);
            }
            if reference.kind == ReferenceKind::Redefinition
                && crate::resolve::root_narrowing(reference).is_some()
            {
                named_arg_parameters.insert(reference.source, reference_id);
            }
        }
        conjugated_declarations.extend(
            self.resolution
                .authored_relationships
                .iter()
                .filter(|relationship| relationship.kind == ReferenceKind::Conjugation)
                .map(|relationship| relationship.source),
        );
        let mut feature_values_by_document = vec![Vec::new(); self.storage.documents.len()];
        let mut valuations_by_declaration = std::collections::BTreeMap::new();
        for value in &self.storage.feature_values {
            let declaration = self
                .storage
                .declaration(value.declaration)
                .ok_or(ResolutionError::InvalidStorage)?;
            feature_values_by_document
                .get_mut(declaration.document.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push(value);
            valuations_by_declaration.insert(value.declaration, value);
        }
        let mut implied_relationships_by_document = vec![Vec::new(); self.storage.documents.len()];
        for relationship in &self.resolution.implied_relationships {
            let source = self
                .storage
                .declaration(relationship.source)
                .ok_or(ResolutionError::InvalidStorage)?;
            implied_relationships_by_document
                .get_mut(source.document.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push(relationship);
        }
        let mut documentation_by_document = vec![Vec::new(); self.storage.documents.len()];
        for record in &self.storage.documentation {
            let declaration = self
                .storage
                .declaration(record.element)
                .ok_or(ResolutionError::InvalidStorage)?;
            documentation_by_document
                .get_mut(declaration.document.index())
                .ok_or(ResolutionError::InvalidStorage)?
                .push(record);
        }
        let variant_members =
            crate::resolve::usage_composition::variant_member_flags(&self.storage)?;
        let per_document = schedule.map_init(
            self.reported_document_indices(reported),
            || self.inherited_feature_queries(),
            |inherited_members, document_index| -> Result<_, ResolutionError> {
                let document_id = DocumentIdx(document_index as u32);
                let mut diagnostics = Vec::new();
                let mut namespace_checks = std::time::Duration::ZERO;
                // Preserve the source context of failures from every descendant diagnostic check.
                (|| -> Result<(), ResolutionError> {
                    let document = &self.storage.documents[document_index];
                    let first = diagnostics.len();

                    for error in sources.parse_errors(document_id) {
                        let parsed = sources
                            .parsed(document_id)
                            .ok_or(ResolutionError::InvalidStorage)?;
                        let range = parse_error_range(parsed, error)
                            .ok_or(ResolutionError::InvalidStorage)?;
                        diagnostics.push(Diagnostic {
                            payload: None,
                            // The parser owns both the code and the sentence; neither is re-derived here.
                            message: error.message.as_str().into(),
                            subject: None,
                            code: DiagnosticCode::Parser {
                                code: match error.code.as_deref() {
                                    Some(code) => code.into(),
                                    None => UNCODED_PARSE_ERROR.into(),
                                },
                                category: parser_diagnostic_category(error.category),
                            },
                            severity: match error.severity {
                                Some(sysml_v2_parser::DiagnosticSeverity::Warning) => {
                                    DiagnosticSeverity::Warning
                                }
                                Some(sysml_v2_parser::DiagnosticSeverity::Error) | None => {
                                    DiagnosticSeverity::Error
                                }
                            },
                            origin: DiagnosticOrigin::Parser,
                            location: DiagnosticLocation {
                                document: document.identity.clone(),
                                range,
                            },
                            related: Box::default(),
                        });
                    }

                    for record in unsupported_by_document
                        .get(document_index)
                        .map(Vec::as_slice)
                        .unwrap_or_default()
                    {
                        let construct = self.unsupported_construct_fact(record)?;
                        let code = construct.code;
                        diagnostics.push(Diagnostic {
                            payload: None,
                            message: code.describe().into(),
                            subject: None,
                            code,
                            severity: DiagnosticSeverity::Warning,
                            origin: DiagnosticOrigin::Semantic,
                            location: DiagnosticLocation {
                                document: document.identity.clone(),
                                range: construct.range,
                            },
                            related: Box::default(),
                        });
                    }

                    for &(reference_id, reference) in references_by_document
                        .get(document_index)
                        .map(Vec::as_slice)
                        .unwrap_or_default()
                    {
                        let source = self
                            .storage
                            .declaration(reference.source)
                            .ok_or(ResolutionError::InvalidStorage)?;
                        let status = self
                            .resolution
                            .outcome(reference_id)
                            .ok_or(ResolutionError::InvalidStorage)?;
                        // Reported once, at the alias whose binding failed.
                        if self.resolution.alias_failures.contains(&reference_id) {
                            continue;
                        }
                        // Without the measurement library a unit cannot be checked at all, and its
                        // absence is an input the workspace did not supply, not a fault at each unit.
                        if reference.kind == ReferenceKind::QuantityUnit
                            && self.expressions.anchors.measurement_unit.is_none()
                        {
                            continue;
                        }
                        // The unit check reports this one, with the units it could be.
                        if reference.kind == ReferenceKind::QuantityUnit
                            && matches!(status, ResolutionStatus::Ambiguous(_))
                        {
                            continue;
                        }
                        let Some((severity, code)) = reference_diagnostic(reference.kind, status)
                        else {
                            continue;
                        };
                        let mut related = Vec::new();
                        let authored_target = self.authored_path(reference.path);
                        // The settled outcome decides the diagnostic. Its source span supplies the
                        // spelling for display, including quotes, chain separators and import suffixes.
                        let spelling = sources
                            .parsed(document_id)
                            .and_then(|parsed| parsed.source.slice(&reference.span))
                            .map(message_spelling)
                            .filter(|spelling| !spelling.is_empty())
                            .unwrap_or_else(|| authored_target.to_string());
                        let mut message = reference_message(
                            &code,
                            reference.kind,
                            &spelling,
                            source.owner.and_then(|owner| self.effective_name(owner)),
                        );
                        if matches!(status, ResolutionStatus::Unresolved) {
                            if let Some((hidden, visibility)) =
                                self.hidden_qualified_segment(reference)?
                            {
                                let name = self.display_name(hidden);
                                message.push_str(&format!(
                                " '{name}' is {visibility}, so the qualified name cannot reach it. \
                                 Make '{name}' public, or use its simple name inside its namespace."
                            ));
                                related
                                    .push(self.related_declaration(hidden, RELATED_HIDDEN_MEMBER)?);
                            }
                        }
                        if let ResolutionStatus::Ambiguous(candidates) = status {
                            // Every candidate, in the resolver's canonical candidate order: choosing one
                            // would settle an ambiguity the publication deliberately left open.
                            for target in self.resolution.ambiguous_candidates(candidates) {
                                related.push(
                                    self.related_declaration(*target, RELATED_AMBIGUOUS_CANDIDATE)?,
                                );
                            }
                        }
                        diagnostics.push(Diagnostic {
                            payload: (code.category()
                                == sysml_contract::DiagnosticCategory::Unresolved)
                                .then(|| {
                                    crate::diagnostics::DiagnosticPayload::UnresolvedReference {
                                        authored_target: authored_target.into_boxed_str(),
                                    }
                                }),
                            message: message.into_boxed_str(),
                            subject: self.symbol_id(reference.source),
                            code,
                            severity,
                            origin: DiagnosticOrigin::Semantic,
                            location: DiagnosticLocation {
                                document: document.identity.clone(),
                                range: document_range(&self.storage, document_id, &reference.span)?,
                            },
                            related: related.into_boxed_slice(),
                        });
                    }

                    let declared = declarations_by_document
                        .get(document_index)
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    let buckets = DocumentCheckBuckets {
                        references: references_by_document
                            .get(document_index)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        feature_ref_operands: feature_ref_operands_by_document
                            .get(document_index)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        feature_values: feature_values_by_document
                            .get(document_index)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        implied_relationships: implied_relationships_by_document
                            .get(document_index)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        documentation: documentation_by_document
                            .get(document_index)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                        variant_members: &variant_members,
                        conjugated_declarations: &conjugated_declarations,
                        valuations_by_declaration: &valuations_by_declaration,
                        named_arg_parameters: &named_arg_parameters,
                    };
                    self.collect_conformance(document_id, declared, &buckets, &mut diagnostics)?;
                    self.collect_structural_conformance(
                        document_id,
                        declared,
                        &buckets,
                        &mut diagnostics,
                    )?;
                    self.collect_expression_conformance(
                        document_id,
                        declared,
                        &buckets,
                        &mut diagnostics,
                    )?;
                    let namespace_started = std::time::Instant::now();
                    Self::collect_namespace_identity(
                        inherited_members,
                        declared,
                        &mut diagnostics,
                    )?;
                    namespace_checks += namespace_started.elapsed();
                    for root in declared {
                        if let Some(first) = duplicate_root_packages.get(root) {
                            let mut diagnostic = self.declaration_diagnostic(
                                *root,
                                DiagnosticCode::DuplicateRootPackage,
                                DiagnosticSeverity::Warning,
                            )?;
                            diagnostic.related = Box::from([self.related_declaration(
                                *first,
                                crate::check::host::RELATED_FIRST_DECLARATION,
                            )?]);
                            diagnostics.push(diagnostic);
                        }
                    }
                    self.collect_host_conformance(
                        document_id,
                        declared,
                        &buckets,
                        &mut diagnostics,
                    )?;
                    self.collect_library_context(
                        document_id,
                        first,
                        standard_library_availability,
                        &buckets,
                        &mut diagnostics,
                    )?;

                    // Ordering is owned here so no consumer has to sort, and so the order cannot vary with
                    // which storage collection a diagnostic happened to come from. The sort is stable, so
                    // parser, unsupported-construct, and reference diagnostics that share a range keep the
                    // order they were derived in.
                    diagnostics[first..].sort_by(|left, right| {
                        left.location
                            .range
                            .cmp(&right.location.range)
                            .then_with(|| left.code.as_str().cmp(right.code.as_str()))
                    });
                    Ok(())
                })()
                .map_err(|error| error.in_document(document_id))?;
                Ok((document_index, diagnostics, namespace_checks))
            },
        );
        // The first failure in document order, before anything is merged.
        let per_document = per_document.into_iter().collect::<Result<Vec<_>, _>>()?;
        // Sized once: growing by doubling would hold the old and new buffers beside every
        // document's own list.
        diagnostics.reserve_exact(
            per_document
                .iter()
                .map(|(_, document_diagnostics, _)| document_diagnostics.len())
                .sum(),
        );
        for (document_index, document_diagnostics, document_namespace_checks) in per_document {
            let offset = |count: usize| {
                u32::try_from(count).map_err(|_| {
                    ResolutionError::DocumentCapacity(DocumentIdx(document_index as u32))
                })
            };
            let first = offset(diagnostics.len())?;
            diagnostics.extend(document_diagnostics);
            by_document[document_index] = (first, offset(diagnostics.len())?);
            namespace_checks += document_namespace_checks;
        }
        Ok(DerivedDiagnostics {
            diagnostics: diagnostics.into_boxed_slice(),
            by_document: by_document.into_boxed_slice(),
            namespace_checks,
        })
    }
}

/// The settled diagnostics of one publication with the per-document ranges that index them.
///
/// The two are derived together and are only correct together, so they are returned together
/// rather than as two calls a caller could interleave.
pub(crate) struct DerivedDiagnostics {
    pub(crate) diagnostics: Box<[Diagnostic]>,
    pub(crate) by_document: Box<[(u32, u32)]>,
    /// A transient observation, excluded from the settled diagnostic facts.
    pub(crate) namespace_checks: std::time::Duration,
}

pub(crate) fn parser_diagnostic_category(
    category: Option<sysml_v2_parser::DiagnosticCategory>,
) -> DiagnosticCategory {
    match category {
        Some(sysml_v2_parser::DiagnosticCategory::ParseError) => {
            DiagnosticCategory::MalformedSyntax
        }
        Some(sysml_v2_parser::DiagnosticCategory::UnsupportedGrammarForm) => {
            DiagnosticCategory::UnsupportedSyntax
        }
        Some(sysml_v2_parser::DiagnosticCategory::UnresolvedSymbol) => {
            DiagnosticCategory::Unresolved
        }
        None => DiagnosticCategory::UnclassifiedParser,
    }
}

pub(crate) fn parse_error_range(
    document: &ParsedDocument,
    error: &ParseError,
) -> Option<TextRange> {
    let start_offset = error.offset?;
    let end_offset = start_offset.checked_add(error.length.unwrap_or(1))?;
    let start = document.source.position_at(start_offset)?;
    let end = document.source.position_at(end_offset).unwrap_or(start);
    Some(TextRange {
        start: TextPosition {
            line: start.line.saturating_sub(1),
            character: u32::try_from(start.column.saturating_sub(1)).ok()?,
        },
        end: TextPosition {
            line: end.line.saturating_sub(1),
            character: u32::try_from(end.column.saturating_sub(1)).ok()?,
        },
    })
}

/// The public code for a construct this publication does not model.
///
/// Exhaustive by construction: a new lowering family cannot be added without deciding its code.
pub(crate) fn unsupported_construct_code(family: UnsupportedFamily) -> DiagnosticCode {
    match family {
        UnsupportedFamily::PackageMember => DiagnosticCode::UnsupportedPackageMember,
        UnsupportedFamily::PartDefinitionMember => DiagnosticCode::UnsupportedPartDefinitionMember,
        UnsupportedFamily::PartUsageMember => DiagnosticCode::UnsupportedPartUsageMember,
        UnsupportedFamily::AttributeMember => DiagnosticCode::UnsupportedAttributeMember,
        UnsupportedFamily::RequirementDefinitionMember => {
            DiagnosticCode::UnsupportedRequirementDefinitionMember
        }
        UnsupportedFamily::PortDefinitionMember => DiagnosticCode::UnsupportedPortDefinitionMember,
        UnsupportedFamily::PortUsageMember => DiagnosticCode::UnsupportedPortUsageMember,
        UnsupportedFamily::ActionDefinitionMember => {
            DiagnosticCode::UnsupportedActionDefinitionMember
        }
        UnsupportedFamily::ActionUsageMember => DiagnosticCode::UnsupportedActionUsageMember,
        UnsupportedFamily::StateDefinitionMember => {
            DiagnosticCode::UnsupportedStateDefinitionMember
        }
        UnsupportedFamily::ConnectionDefinitionMember => {
            DiagnosticCode::UnsupportedConnectionDefinitionMember
        }
        UnsupportedFamily::InterfaceDefinitionMember => {
            DiagnosticCode::UnsupportedInterfaceDefinitionMember
        }
        UnsupportedFamily::ViewDefinitionMember => DiagnosticCode::UnsupportedViewDefinitionMember,
        UnsupportedFamily::ConstraintDefinitionMember => {
            DiagnosticCode::UnsupportedConstraintDefinitionMember
        }
        UnsupportedFamily::CalcDefinitionMember => DiagnosticCode::UnsupportedCalcDefinitionMember,
        UnsupportedFamily::RenderingDefinitionMember => {
            DiagnosticCode::UnsupportedRenderingDefinitionMember
        }
        UnsupportedFamily::OccurrenceDefinitionMember => {
            DiagnosticCode::UnsupportedOccurrenceDefinitionMember
        }
        UnsupportedFamily::AnalysisCaseDefinitionMember => {
            DiagnosticCode::UnsupportedAnalysisCaseDefinitionMember
        }
        UnsupportedFamily::CaseDefinitionMember => DiagnosticCode::UnsupportedCaseDefinitionMember,
        UnsupportedFamily::VerificationCaseDefinitionMember => {
            DiagnosticCode::UnsupportedVerificationCaseDefinitionMember
        }
        UnsupportedFamily::UseCaseDefinitionMember => {
            DiagnosticCode::UnsupportedUseCaseDefinitionMember
        }
        UnsupportedFamily::ReferenceUsageMember => DiagnosticCode::UnsupportedReferenceUsageMember,
        UnsupportedFamily::RelationshipBodyMember => {
            DiagnosticCode::UnsupportedRelationshipBodyMember
        }
        UnsupportedFamily::ParserUnsupported => DiagnosticCode::UnsupportedParserConstruct,
    }
}

/// What one authored reference's settled outcome reports, or `None` when it resolved.
///
/// A resolved reference has nothing to report; that is not the same answer as any of the failure
/// states below, and the three failure classes stay distinct all the way to the consumer.
pub(crate) fn reference_diagnostic(
    kind: ReferenceKind,
    status: ResolutionStatus,
) -> Option<(DiagnosticSeverity, DiagnosticCode)> {
    match status {
        ResolutionStatus::Resolved(_) => None,
        ResolutionStatus::Unresolved => Some((
            DiagnosticSeverity::Warning,
            match kind {
                ReferenceKind::FeatureTyping => DiagnosticCode::UnresolvedTypeReference,
                ReferenceKind::Subclassification => DiagnosticCode::UnresolvedSpecializesReference,
                ReferenceKind::NamespaceImport | ReferenceKind::MembershipImport => {
                    DiagnosticCode::UnresolvedImportTarget
                }
                // A view names what it shows; an expose target that resolves to nothing means the
                // view shows nothing, which is a different thing to a reader than an unresolved
                // name in a declaration.
                ReferenceKind::ViewExpose => DiagnosticCode::ViewExposeUnresolved,
                _ => DiagnosticCode::UnresolvedReference,
            },
        )),
        ResolutionStatus::Unsupported => Some((
            DiagnosticSeverity::Warning,
            match kind {
                ReferenceKind::NamespaceImport
                | ReferenceKind::MembershipImport
                | ReferenceKind::FilterImport => DiagnosticCode::UnsupportedFilteredImport,
                _ => DiagnosticCode::UnsupportedReference,
            },
        )),
        ResolutionStatus::NonConverged => Some((
            DiagnosticSeverity::Error,
            DiagnosticCode::NonConvergedResolution,
        )),
        ResolutionStatus::Ambiguous(_) => Some((
            DiagnosticSeverity::Error,
            match kind {
                ReferenceKind::NamespaceImport | ReferenceKind::MembershipImport => {
                    DiagnosticCode::AmbiguousImportTarget
                }
                _ => DiagnosticCode::AmbiguousReference,
            },
        )),
    }
}

/// A reference's source text as one line: whitespace outside quoted names is dropped, so a
/// qualified name or feature chain written across lines reads as it resolves.
fn message_spelling(source: &str) -> String {
    let mut spelling = String::with_capacity(source.len());
    let mut quoted = false;
    let mut escaped = false;
    for character in source.trim().chars() {
        if quoted {
            spelling.push(character);
            match character {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '\'' => quoted = false,
                _ => {}
            }
        } else if character == '\'' {
            quoted = true;
            spelling.push(character);
        } else if !character.is_whitespace() {
            spelling.push(character);
        }
    }
    spelling
}

/// `target` set off in a message: in quotes, unless it carries SysML name quotes already, which
/// a second pair would double (`''My Engine''`).
fn quoted_target(target: &str) -> String {
    if target.contains('\'') {
        target.to_owned()
    } else {
        format!("'{target}'")
    }
}

fn reference_message(
    code: &DiagnosticCode,
    kind: ReferenceKind,
    target: &str,
    owner: Option<&str>,
) -> String {
    let target = quoted_target(target);
    match code {
        DiagnosticCode::UnresolvedTypeReference => format!("Type {target} does not resolve."),
        DiagnosticCode::UnresolvedSpecializesReference => {
            format!("Specialization target {target} does not resolve.")
        }
        DiagnosticCode::UnresolvedImportTarget => {
            format!("Import target {target} does not resolve.")
        }
        DiagnosticCode::ViewExposeUnresolved => {
            format!("Expose target {target} does not resolve.")
        }
        DiagnosticCode::UnresolvedReference
            if matches!(
                kind,
                ReferenceKind::Redefinition | ReferenceKind::Subsetting
            ) =>
        {
            match owner {
                Some(owner) => format!("Feature {target} does not resolve in '{owner}'."),
                None => format!("Feature {target} does not resolve."),
            }
        }
        DiagnosticCode::UnresolvedReference => format!("Reference {target} does not resolve."),
        DiagnosticCode::AmbiguousImportTarget => {
            format!("Import target {target} names several elements.")
        }
        DiagnosticCode::AmbiguousReference => {
            format!("Reference {target} names several elements.")
        }
        DiagnosticCode::UnsupportedFilteredImport => {
            format!("Filtered import target {target} is parsed but not semantically supported.")
        }
        DiagnosticCode::UnsupportedReference => {
            format!("Reference {target} uses a form that is not semantically supported.")
        }
        DiagnosticCode::NonConvergedResolution => {
            format!("Resolution did not converge for reference {target}.")
        }
        _ => code.describe().into(),
    }
}

pub(crate) fn valid_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && characters.all(identifier_character)
}
