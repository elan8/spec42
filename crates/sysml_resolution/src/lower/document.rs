//! Phase 2, per document: one document's authored facts, lowered in isolation and spliced.
//!
//! Lowering is a pure function of one parsed document. Nothing in the walk reads another
//! document's declarations, symbols, or paths -- every ordinal counter it keeps is keyed by a
//! document, or by a declaration that document owns. That is what makes the product below a
//! *value*: [`lower_document`] runs the ordinary lowering walk against a builder holding only that
//! one document, so every identity it mints lands in a document-local id space starting at zero.
//!
//! [`SemanticModelBuilder::splice`] then relocates that value into the whole-build arenas. The
//! relocation is total and mechanical -- every identity-typed field of every record is named here,
//! so a new field of a lowered record does not compile until it has been given a relocation -- and
//! it visits the local symbols and paths in local id order, which is the order the walk first
//! encountered them. A build that splices document by document therefore assigns exactly the
//! identities a build that lowered document by document into one shared builder would.
//!
//! Reuse follows from that: the product is keyed by content digest alone, because content is the
//! only input the walk reads.

use std::sync::Arc;

use sysml_v2_parser::ParsedDocument;

use crate::lower::facts::AuthoredExpression;
use crate::lower::facts::AuthoredFilterCondition;
use crate::lower::facts::AuthoredInvocation;
use crate::lower::facts::AuthoredReference;
use crate::lower::facts::AuthoredRelationshipDeclaration;
use crate::lower::facts::AuthoredUnitToken;
use crate::lower::facts::ConstructorExpressionRecord;
use crate::lower::facts::Declaration;
use crate::lower::facts::DeclarationFacts;
use crate::lower::facts::DocumentationRecord;
use crate::lower::facts::ExpressionArgumentRecord;
use crate::lower::facts::FeatureChainExpressionRecord;
use crate::lower::facts::FeatureReferenceExpressionRecord;
use crate::lower::facts::FeatureValueRecord;
use crate::lower::facts::MembershipRecord;
use crate::lower::facts::MetadataAnnotationRecord;
use crate::lower::facts::OperatorExpressionRecord;
use crate::lower::facts::OwnedEndFeature;
use crate::lower::facts::OwnedEndRecord;
use crate::lower::facts::ParserReferenceId;
use crate::lower::facts::PendingEvaluationFact;
use crate::lower::facts::RecoveryRecord;
use crate::lower::facts::ThenSource;
use crate::lower::facts::UnsupportedRecord;
use crate::lower::intern::SymbolPathArena;
use crate::lower::intern::SymbolTable;
use crate::lower::SemanticModelBuilder;
use crate::model::AuthoredReferenceId;
use crate::model::ConstructionError;
use crate::model::DeclarationId;
use crate::model::DocumentIdx;
use crate::model::NameId;
use crate::model::SymbolPathId;

/// One document's lowering product, in a document-local identity space.
///
/// Every `DocumentIdx` inside is [`DocumentIdx::from_index(0)`]; every `DeclarationId`,
/// `AuthoredReferenceId`, `NameId` and `SymbolPathId` indexes this value's own arenas. The value
/// is immutable and shareable: a publication authority holds it behind an `Arc` and splices the
/// same value into every later build whose document has the same content.
#[derive(Debug)]
pub(crate) struct LoweredDocument {
    pub(crate) declarations: Box<[Declaration]>,
    pub(crate) declaration_facts: Box<[DeclarationFacts]>,
    pub(crate) memberships: Box<[MembershipRecord]>,
    pub(crate) references: Box<[AuthoredReference]>,
    pub(crate) relationship_declarations: Box<[AuthoredRelationshipDeclaration]>,
    pub(crate) documentation: Box<[DocumentationRecord]>,
    pub(crate) feature_values: Box<[FeatureValueRecord]>,
    pub(crate) operator_expressions: Box<[OperatorExpressionRecord]>,
    pub(crate) expression_arguments: Box<[ExpressionArgumentRecord]>,
    pub(crate) constructor_expressions: Box<[ConstructorExpressionRecord]>,
    pub(crate) feature_chain_expressions: Box<[FeatureChainExpressionRecord]>,
    pub(crate) feature_reference_expressions: Box<[FeatureReferenceExpressionRecord]>,
    pub(crate) metadata_annotations: Box<[MetadataAnnotationRecord]>,
    pub(crate) unsupported: Box<[UnsupportedRecord]>,
    pub(crate) recovery: Box<[RecoveryRecord]>,
    pub(crate) evaluation_facts: Box<[PendingEvaluationFact]>,
    pub(crate) unit_tokens: Box<[AuthoredUnitToken]>,
    pub(crate) filter_conditions: Box<[AuthoredFilterCondition]>,
    pub(crate) invocations: Box<[AuthoredInvocation]>,
    pub(crate) assignments: Box<[crate::lower::facts::AssignmentRecord]>,
    pub(crate) trigger_invocations: Box<[crate::lower::facts::TriggerInvocationRecord]>,
    pub(crate) unlowered_expressions: Box<[crate::lower::facts::UnloweredExpressionSite]>,
    pub(crate) owned_end_features: Box<[OwnedEndRecord]>,
    /// The names this document interned, in the order the walk first interned them.
    pub(crate) symbols: SymbolTable,
    /// The qualified paths this document interned, in the order the walk first interned them.
    pub(crate) paths: SymbolPathArena,
}

/// Lowers one parsed document on its own, yielding a relocatable product.
///
/// The walk is the ordinary one: this admits the document to a fresh builder and calls the same
/// `canonicalize_document` a whole-build lowering calls, so there is no second lowering
/// implementation to drift from the first.
pub(crate) fn lower_document(
    parsed: Arc<ParsedDocument>,
    language: source_identity::SourceLanguage,
) -> Result<LoweredDocument, ConstructionError> {
    let mut builder = SemanticModelBuilder::default();
    // The identity, role, digest and parse errors of the admitted document are not read by the
    // lowering walk; they belong to the whole build, which supplies its own when it splices. The
    // language is read: it selects the metaclass of productions the two languages share.
    let document = builder.admit_document(
        "",
        source_identity::SourceRole::Workspace,
        language,
        source_identity::ContentDigest::of_bytes(&[]),
        parsed,
        Vec::new(),
    )?;
    builder.canonicalize_document(document)?;
    Ok(LoweredDocument {
        declarations: builder.declarations.into_boxed_slice(),
        declaration_facts: builder.declaration_facts.into_boxed_slice(),
        memberships: builder.memberships.into_boxed_slice(),
        references: builder.references.into_boxed_slice(),
        relationship_declarations: builder.relationship_declarations.into_boxed_slice(),
        documentation: builder.documentation.into_boxed_slice(),
        feature_values: builder.feature_values.into_boxed_slice(),
        operator_expressions: builder.operator_expressions.into_boxed_slice(),
        expression_arguments: builder.expression_arguments.into_boxed_slice(),
        constructor_expressions: builder.constructor_expressions.into_boxed_slice(),
        feature_chain_expressions: builder.feature_chain_expressions.into_boxed_slice(),
        feature_reference_expressions: builder.feature_reference_expressions.into_boxed_slice(),
        metadata_annotations: builder.metadata_annotations.into_boxed_slice(),
        unsupported: builder.unsupported.into_boxed_slice(),
        recovery: builder.recovery.into_boxed_slice(),
        evaluation_facts: builder.evaluation_facts.into_boxed_slice(),
        unit_tokens: builder.unit_tokens.into_boxed_slice(),
        filter_conditions: builder.filter_conditions.into_boxed_slice(),
        invocations: builder.invocations.into_boxed_slice(),
        assignments: builder.assignments.into_boxed_slice(),
        trigger_invocations: builder.trigger_invocations.into_boxed_slice(),
        unlowered_expressions: builder.unlowered_expressions.into_boxed_slice(),
        owned_end_features: builder.owned_end_features.into_boxed_slice(),
        symbols: builder.symbols.freeze(),
        paths: builder.paths.freeze(),
    })
}

/// The identity translation from one document's local space into the whole build's arenas.
struct Relocation {
    document: DocumentIdx,
    declaration_base: usize,
    reference_base: usize,
    symbols: Vec<NameId>,
    paths: Vec<SymbolPathId>,
}

impl Relocation {
    fn declaration(&self, local: DeclarationId) -> Result<DeclarationId, ConstructionError> {
        DeclarationId::from_index(
            local
                .index()
                .checked_add(self.declaration_base)
                .ok_or(ConstructionError::Capacity)?,
        )
    }

    fn reference(
        &self,
        local: AuthoredReferenceId,
    ) -> Result<AuthoredReferenceId, ConstructionError> {
        AuthoredReferenceId::from_index(
            local
                .index()
                .checked_add(self.reference_base)
                .ok_or(ConstructionError::Capacity)?,
        )
    }

    fn symbol(&self, local: NameId) -> Result<NameId, ConstructionError> {
        self.symbols
            .get(local.index())
            .copied()
            .ok_or(ConstructionError::InvalidIdentity)
    }

    fn declared_name(
        &self,
        name: super::facts::DeclaredName,
    ) -> Result<super::facts::DeclaredName, ConstructionError> {
        use super::facts::DeclaredName;
        match name {
            DeclaredName::Absent => Ok(DeclaredName::Absent),
            DeclaredName::Malformed => Ok(DeclaredName::Malformed),
            DeclaredName::Resolved(name) => self.symbol(name).map(DeclaredName::Resolved),
        }
    }

    fn optional_symbol(&self, local: Option<NameId>) -> Result<Option<NameId>, ConstructionError> {
        local.map(|id| self.symbol(id)).transpose()
    }

    fn path(&self, local: SymbolPathId) -> Result<SymbolPathId, ConstructionError> {
        self.paths
            .get(local.index())
            .copied()
            .ok_or(ConstructionError::InvalidIdentity)
    }

    /// A parser reference's local id indexes its own document's parse tree, which splicing does
    /// not change; only the document it names moves.
    fn parser_reference(&self, local: ParserReferenceId) -> ParserReferenceId {
        ParserReferenceId {
            document: self.document,
            local: local.local,
        }
    }

    fn expression(&self, expression: &AuthoredExpression) -> AuthoredExpression {
        AuthoredExpression {
            document: self.document,
            grammar: expression.grammar,
            operand_start: expression.operand_start,
            operand_scope: expression.operand_scope,
            node: expression.node.clone(),
        }
    }
}

impl SemanticModelBuilder {
    /// Splices one document's lowering product into this build's arenas under `document`.
    ///
    /// `document` must be the id `admit_document` returned for exactly the parsed tree `lowered`
    /// was produced from; the caller owns that pairing, and the memo that keys the product by
    /// content digest is what makes it hold.
    pub(crate) fn splice(
        &mut self,
        document: DocumentIdx,
        lowered: &LoweredDocument,
    ) -> Result<(), ConstructionError> {
        let mut relocation = Relocation {
            document,
            declaration_base: self.declarations.len(),
            reference_base: self.references.len(),
            symbols: Vec::new(),
            paths: Vec::new(),
        };
        // Local id order is first-interned order, so replaying it here appends to the whole-build
        // tables in exactly the order a walk of this document would have.
        relocation
            .symbols
            .try_reserve(lowered.symbols.len())
            .map_err(|_| ConstructionError::Capacity)?;
        for index in 0..lowered.symbols.len() {
            let local = NameId::from_index(index)?;
            let text = lowered
                .symbols
                .get(local)
                .ok_or(ConstructionError::InvalidIdentity)?;
            let interned = self.symbols.intern(text)?;
            relocation.symbols.push(interned);
        }
        relocation
            .paths
            .try_reserve(lowered.paths.len())
            .map_err(|_| ConstructionError::Capacity)?;
        let mut segments = Vec::new();
        for index in 0..lowered.paths.len() {
            let local = SymbolPathId::from_index(index)?;
            let (local_segments, rooted) = lowered
                .paths
                .get(local)
                .ok_or(ConstructionError::InvalidIdentity)?;
            segments.clear();
            segments
                .try_reserve(local_segments.len())
                .map_err(|_| ConstructionError::Capacity)?;
            for segment in local_segments {
                segments.push(relocation.symbol(*segment)?);
            }
            let interned = self.paths.push(&segments, rooted)?;
            relocation.paths.push(interned);
        }

        reserve(&mut self.declarations, lowered.declarations.len())?;
        reserve(&mut self.declaration_facts, lowered.declaration_facts.len())?;
        for (declaration, facts) in lowered
            .declarations
            .iter()
            .zip(lowered.declaration_facts.iter())
        {
            self.declarations.push(Declaration {
                document,
                owner: declaration
                    .owner
                    .map(|owner| relocation.declaration(owner))
                    .transpose()?,
                name: relocation.declared_name(declaration.name)?,
                anonymous_ordinal: declaration.anonymous_ordinal,
                kind: declaration.kind,
                span: declaration.span,
            });
            self.declaration_facts.push(DeclarationFacts {
                short_name: relocation.declared_name(facts.short_name)?,
                derived_name: relocation.optional_symbol(facts.derived_name)?,
                view_rendering_reference: facts
                    .view_rendering_reference
                    .map(|reference| relocation.reference(reference))
                    .transpose()?,
                cross_feature_projection: facts
                    .cross_feature_projection
                    .map(|projection| {
                        Ok::<_, ConstructionError>(super::facts::CrossFeatureProjection {
                            cross_feature: relocation.declaration(projection.cross_feature)?,
                            owned_cross_feature: relocation
                                .declaration(projection.owned_cross_feature)?,
                        })
                    })
                    .transpose()?,
                expression_result: facts
                    .expression_result
                    .map(|result| relocation.declaration(result))
                    .transpose()?,
                implicit_transition_source: facts
                    .implicit_transition_source
                    .map(|source| relocation.declaration(source))
                    .transpose()?,
                then_source: facts
                    .then_source
                    .map(|source| {
                        Ok::<_, ConstructionError>(match source {
                            ThenSource::Declaration(id) => {
                                ThenSource::Declaration(relocation.declaration(id)?)
                            }
                            ThenSource::InitialNode(id) => {
                                ThenSource::InitialNode(relocation.declaration(id)?)
                            }
                        })
                    })
                    .transpose()?,
                ..facts.clone()
            });
        }

        reserve(&mut self.memberships, lowered.memberships.len())?;
        for membership in lowered.memberships.iter() {
            self.memberships.push(MembershipRecord {
                member: relocation.declaration(membership.member)?,
                kind: membership.kind,
                visibility: membership.visibility,
                role: membership.role,
                span: membership.span,
            });
        }

        reserve(&mut self.references, lowered.references.len())?;
        for reference in lowered.references.iter() {
            self.references.push(AuthoredReference {
                source: relocation.declaration(reference.source)?,
                kind: reference.kind,
                target: relocation.parser_reference(reference.target),
                path: relocation.path(reference.path)?,
                operand_spelling: reference
                    .operand_spelling
                    .map(|spelling| relocation.symbol(spelling))
                    .transpose()?,
                ordinal: reference.ordinal,
                import: reference.import,
                flags: reference.flags,
                member_access_narrowings: reference
                    .member_access_narrowings
                    .iter()
                    .map(|narrowing| {
                        Ok(crate::lower::facts::MemberAccessNarrowing {
                            segment_count: narrowing.segment_count,
                            target: match narrowing.target {
                                crate::lower::facts::MemberAccessTarget::Reference(reference) => {
                                    crate::lower::facts::MemberAccessTarget::Reference(
                                        relocation.reference(reference)?,
                                    )
                                }
                                crate::lower::facts::MemberAccessTarget::ExpressionResult(
                                    result,
                                ) => crate::lower::facts::MemberAccessTarget::ExpressionResult(
                                    relocation.declaration(result)?,
                                ),
                            },
                        })
                    })
                    .collect::<Result<Vec<_>, ConstructionError>>()?
                    .into_boxed_slice(),
                chaining_feature_ends: reference.chaining_feature_ends.clone(),
                span: reference.span,
            });
        }

        reserve(
            &mut self.relationship_declarations,
            lowered.relationship_declarations.len(),
        )?;
        for relationship in lowered.relationship_declarations.iter() {
            self.relationship_declarations
                .push(AuthoredRelationshipDeclaration {
                    kind: relationship.kind,
                    source: relocation.reference(relationship.source)?,
                    target: relocation.reference(relationship.target)?,
                    span: relationship.span,
                });
        }

        reserve(&mut self.documentation, lowered.documentation.len())?;
        for record in lowered.documentation.iter() {
            self.documentation.push(DocumentationRecord {
                element: relocation.declaration(record.element)?,
                form: record.form,
                locale: relocation.optional_symbol(record.locale)?,
                language: relocation.optional_symbol(record.language)?,
                text: relocation.symbol(record.text)?,
                span: record.span,
                body_span: record.body_span,
            });
        }

        reserve(&mut self.feature_values, lowered.feature_values.len())?;
        for record in lowered.feature_values.iter() {
            self.feature_values.push(FeatureValueRecord {
                declaration: relocation.declaration(record.declaration)?,
                value: relocation.declaration(record.value)?,
                result: relocation.declaration(record.result)?,
                kind: record.kind,
                is_default: record.is_default,
                has_operator: record.has_operator,
                is_expression_body: record.is_expression_body,
                span: record.span,
            });
        }

        reserve(
            &mut self.operator_expressions,
            lowered.operator_expressions.len(),
        )?;
        for record in lowered.operator_expressions.iter() {
            self.operator_expressions.push(OperatorExpressionRecord {
                expression: relocation.declaration(record.expression)?,
                result: relocation.declaration(record.result)?,
                kind: record.kind,
            });
        }

        reserve(
            &mut self.expression_arguments,
            lowered.expression_arguments.len(),
        )?;
        for record in lowered.expression_arguments.iter() {
            self.expression_arguments.push(ExpressionArgumentRecord {
                expression: relocation.declaration(record.expression)?,
                argument: relocation.declaration(record.argument)?,
                result: relocation.declaration(record.result)?,
                ordinal: record.ordinal,
            });
        }

        reserve(
            &mut self.constructor_expressions,
            lowered.constructor_expressions.len(),
        )?;
        for record in lowered.constructor_expressions.iter() {
            self.constructor_expressions
                .push(ConstructorExpressionRecord {
                    expression: relocation.declaration(record.expression)?,
                    result: relocation.declaration(record.result)?,
                });
        }

        reserve(
            &mut self.feature_chain_expressions,
            lowered.feature_chain_expressions.len(),
        )?;
        for record in lowered.feature_chain_expressions.iter() {
            self.feature_chain_expressions
                .push(FeatureChainExpressionRecord {
                    expression: relocation.declaration(record.expression)?,
                    result: relocation.declaration(record.result)?,
                    input_parameter: relocation.declaration(record.input_parameter)?,
                    source_target: relocation.declaration(record.source_target)?,
                    subsetting_chain: relocation.declaration(record.subsetting_chain)?,
                });
        }

        reserve(
            &mut self.feature_reference_expressions,
            lowered.feature_reference_expressions.len(),
        )?;
        for record in lowered.feature_reference_expressions.iter() {
            self.feature_reference_expressions
                .push(FeatureReferenceExpressionRecord {
                    expression: relocation.declaration(record.expression)?,
                    result: relocation.declaration(record.result)?,
                });
        }

        reserve(
            &mut self.metadata_annotations,
            lowered.metadata_annotations.len(),
        )?;
        for record in lowered.metadata_annotations.iter() {
            self.metadata_annotations.push(MetadataAnnotationRecord {
                annotation: relocation.declaration(record.annotation)?,
                annotated_element: relocation.declaration(record.annotated_element)?,
                form: record.form,
            });
        }

        reserve(&mut self.unsupported, lowered.unsupported.len())?;
        for record in lowered.unsupported.iter() {
            self.unsupported.push(UnsupportedRecord {
                document,
                family: record.family,
                span: record.span,
            });
        }

        reserve(&mut self.recovery, lowered.recovery.len())?;
        for record in lowered.recovery.iter() {
            self.recovery.push(RecoveryRecord {
                document,
                span: record.span,
            });
        }

        reserve(&mut self.evaluation_facts, lowered.evaluation_facts.len())?;
        for fact in lowered.evaluation_facts.iter() {
            self.evaluation_facts.push(PendingEvaluationFact {
                declaration: relocation.declaration(fact.declaration)?,
                expression: relocation.expression(&fact.expression),
            });
        }

        reserve(&mut self.unit_tokens, lowered.unit_tokens.len())?;
        for token in lowered.unit_tokens.iter() {
            self.unit_tokens.push(AuthoredUnitToken {
                declaration: relocation.declaration(token.declaration)?,
                document,
                ordinal: token.ordinal,
                text: relocation.symbol(token.text)?,
                span: token.span,
                reference: token.reference,
            });
        }

        reserve(&mut self.filter_conditions, lowered.filter_conditions.len())?;
        for condition in lowered.filter_conditions.iter() {
            self.filter_conditions.push(AuthoredFilterCondition {
                owner: relocation.declaration(condition.owner)?,
                document,
                form: condition.form,
                span: condition.span,
                expression: relocation.expression(&condition.expression),
                predicate: condition.predicate.clone(),
            });
        }

        reserve(&mut self.invocations, lowered.invocations.len())?;
        for invocation in lowered.invocations.iter() {
            self.invocations.push(AuthoredInvocation {
                declaration: relocation.declaration(invocation.declaration)?,
                document,
                callee: relocation.reference(invocation.callee)?,
                argument_count: invocation.argument_count,
                span: invocation.span,
            });
        }

        reserve(
            &mut self.unlowered_expressions,
            lowered.unlowered_expressions.len(),
        )?;
        for record in lowered.unlowered_expressions.iter() {
            self.unlowered_expressions
                .push(crate::lower::facts::UnloweredExpressionSite {
                    site: relocation.declaration(record.site)?,
                    kind: record.kind,
                });
        }

        reserve(
            &mut self.trigger_invocations,
            lowered.trigger_invocations.len(),
        )?;
        for record in lowered.trigger_invocations.iter() {
            use crate::lower::facts::TriggerArgument;
            self.trigger_invocations
                .push(crate::lower::facts::TriggerInvocationRecord {
                    expression: relocation.declaration(record.expression)?,
                    argument: match record.argument {
                        TriggerArgument::FeatureReference(reference) => {
                            TriggerArgument::FeatureReference(relocation.reference(reference)?)
                        }
                        other => other,
                    },
                });
        }

        reserve(&mut self.assignments, lowered.assignments.len())?;
        for record in lowered.assignments.iter() {
            self.assignments
                .push(crate::lower::facts::AssignmentRecord {
                    assignment: relocation.declaration(record.assignment)?,
                    target_parameter: relocation.declaration(record.target_parameter)?,
                    starting_at: relocation.declaration(record.starting_at)?,
                    accessed_feature: relocation.declaration(record.accessed_feature)?,
                    referent: record
                        .referent
                        .map(|referent| relocation.reference(referent))
                        .transpose()?,
                });
        }

        reserve(
            &mut self.owned_end_features,
            lowered.owned_end_features.len(),
        )?;
        for record in lowered.owned_end_features.iter() {
            self.owned_end_features.push(OwnedEndRecord {
                owner: relocation.declaration(record.owner)?,
                end: match record.end {
                    OwnedEndFeature::Declared(end) => {
                        OwnedEndFeature::Declared(relocation.declaration(end)?)
                    }
                    OwnedEndFeature::Bare(reference) => {
                        OwnedEndFeature::Bare(relocation.reference(reference)?)
                    }
                    OwnedEndFeature::Flow { end, reference } => OwnedEndFeature::Flow {
                        end: relocation.declaration(end)?,
                        reference: relocation.reference(reference)?,
                    },
                },
            });
        }

        debug_assert_eq!(self.declarations.len(), self.declaration_facts.len());
        Ok(())
    }
}

fn reserve<T>(target: &mut Vec<T>, additional: usize) -> Result<(), ConstructionError> {
    target
        .try_reserve(additional)
        .map_err(|_| ConstructionError::Capacity)
}
