//! The expression-conformance rules, decided from settled facts at the publication barrier.
//!
//! Every rule here reads what [`super::expression`] settled -- an evaluation state, a unit's
//! resolution, the measurement reference a type requires -- and asks a specialization question
//! about it. The pinned standard-library exceptions affect reporting only.
//!
//! # What the legacy check did instead
//!
//! The deleted graph-backed expression check decided a feature's expected type by
//! testing whether its authored type reference ended in `::Boolean`, decided a value's type by
//! testing whether the value text spelled `true`, matched enumeration values by comparing a string
//! literal against member names, and found units by searching the whole graph for a node whose
//! name ended in `Unit`. Those inferences agree with the model often enough to look right and are
//! wrong exactly where a model is unusual -- an inherited type, a renamed library, a value that is
//! a computed constant rather than a literal.
//!
//! Computed scalar expressions use settled static result typing from canonical function
//! signatures. Literal reporting retains the existing comparability policy: an Integer
//! literal may denote a value in a narrower datatype such as Natural. A computed Integer
//! result does not acquire that narrower static type from its evaluated magnitude.

use crate::check::conformance;
use crate::index::expressions::conforms;
use crate::index::expressions::owner_path_matches;
use crate::index::expressions::RequiredMeasurement;
use crate::index::expressions::UnitOutcome;
use crate::index::types::TypeIndex;
use crate::lower::facts::ExpressionOperandRole;
use crate::lower::facts::FilterForm;
use crate::lower::facts::ParameterDirection;
use crate::model::element_kind::element_kind;
use crate::model::render as writer;
use crate::model::resolver::SemanticModel;
use crate::model::span::document_range;
use crate::model::AuthoredReferenceId;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::DocumentIdx;
use crate::model::ReferenceKind;
use crate::resolve::results::ResolutionError;
use crate::resolve::results::ResolutionStatus;
use crate::Diagnostic;
use crate::DiagnosticCode;
use crate::DiagnosticLocation;
use crate::DiagnosticOrigin;
use crate::DiagnosticSeverity;
use sysml_contract::ElementKind;

use crate::evaluation::EvaluatedScalar;

/// The note attached to each admitted unit an ambiguous token could have named.
pub(crate) const RELATED_UNIT_CANDIDATE: &str = "Admitted unit with this symbol.";
/// The note attached to each measurement reference the feature's type admits.
pub(crate) const RELATED_EXPECTED_DIMENSION: &str =
    "Measurement reference the feature's type admits.";
/// The note attached to the calculation an incomplete invocation calls.
pub(crate) const RELATED_CALLEE: &str = "Calculation invoked here.";

/// Whether two types are comparable: one is the other, or one specialises the other.
///
/// Literal compatibility uses this rather than rejecting every integer literal bound to Natural.
/// KerML types a literal `3` as `ScalarValues::Integer`, and a feature declared `Natural` is
/// narrower than that, so a conformance test in either single direction would report every
/// authored natural number. What is genuinely wrong is a value from an unrelated branch of the
/// type hierarchy -- a string where a number belongs, a boolean where a mass does -- and those are
/// exactly the pairs with no path between them.
pub(crate) fn comparable(types: &TypeIndex, left: DeclarationId, right: DeclarationId) -> bool {
    conforms(types, left, right) || conforms(types, right, left)
}

struct ValueTypeConflict {
    severity: DiagnosticSeverity,
    actual: ValueType,
    expected: DeclarationId,
}

enum ValueType {
    Types(Box<[DeclarationId]>),
    MeasuredQuantity,
}

impl<D> SemanticModel<D> {
    /// Appends every expression-conformance diagnostic authored in `document`.
    ///
    /// Ordering is the caller's: [`Self::derive_diagnostics`] sorts each document's diagnostics by
    /// range and code once every producer has contributed.
    pub(crate) fn collect_expression_conformance(
        &self,
        document: DocumentIdx,
        declared: &[DeclarationId],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        self.collect_value_conformance(document, diagnostics)?;
        self.collect_assignment_time_variation(document, diagnostics)?;
        self.collect_unit_conformance(document, diagnostics)?;
        if let Some(mismatches) = self.physical_dimensions.mismatches.get(&document) {
            for mismatch in mismatches {
                let name = |id| {
                    self.storage
                        .declaration_facts(id)
                        .and_then(|facts| facts.short_name.resolved())
                        .and_then(|name| self.storage.symbol(name))
                        .unwrap_or_else(|| self.display_name(id))
                        .to_owned()
                };
                diagnostics.push(Diagnostic {
                    payload: None,
                    message: format!(
                        "Operator '{}' combines incompatible quantity dimensions {} and {}.",
                        mismatch.operator.as_str(),
                        mismatch.left.display(name),
                        mismatch.right.display(name),
                    )
                    .into(),
                    code: DiagnosticCode::IncompatibleQuantityDimensions,
                    severity: DiagnosticSeverity::Warning,
                    origin: DiagnosticOrigin::Semantic,
                    subject: self.symbol_id(mismatch.declaration),
                    location: DiagnosticLocation {
                        document: writer::document_identity(self, document).into(),
                        range: document_range(&self.storage, document, &mismatch.span)?,
                    },
                    related: Box::default(),
                });
            }
        }
        self.collect_boolean_expressions(document, declared, diagnostics)?;
        self.collect_invocation_arity(document, diagnostics)?;
        self.collect_invocation_instantiated_types(document, diagnostics)?;
        self.collect_feature_reference_referents(document, diagnostics)?;
        self.collect_instantiation_argument_redefinitions(document, diagnostics)?;
        self.collect_trigger_invocation_arguments(document, diagnostics)?;
        Ok(())
    }

    /// The evaluated value one declaration settled to, if it settled to one at all.
    pub(crate) fn evaluated_value(&self, declaration: DeclarationId) -> Option<EvaluatedScalar> {
        self.evaluation_for(declaration).value().cloned()
    }

    /// Reports an authored value whose type is unrelated to the feature it is assigned to.
    ///
    /// Two authored forms, one rule: `attribute mass : Mass = "heavy";` binds a value to the
    /// feature it is declared on, and `assign target := "heavy";` binds one to the feature its
    /// left-hand side resolves to. Both compare the same two facts -- what the value evaluated to,
    /// and what the receiving feature is typed by -- so they differ only in where the receiving
    /// feature comes from and where the diagnostic is reported.
    ///
    /// A measured quantity cannot bind a scalar datatype. Quantity-typed receivers also check
    /// unit compatibility. Bare scalar values have to satisfy the receiving feature's types.
    /// A value written as an expression body (`default {true}`) is an Expression, not a scalar, and
    /// is not compared.
    pub(crate) fn collect_value_conformance(
        &self,
        document: DocumentIdx,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        for value in self.storage.feature_values.iter() {
            let declaration = self
                .storage
                .declaration(value.declaration)
                .ok_or(ResolutionError::InvalidStorage)?;
            // An expression body binds the feature to the Expression, whose type is not the
            // scalar type of the result it evaluates to.
            if declaration.document != document || value.is_expression_body {
                continue;
            }
            let Some(conflict) = self.value_type_conflict(value.declaration, value.declaration)
            else {
                continue;
            };
            let reference_value = self.is_reference_value_receiver(value.declaration);
            let code = if reference_value {
                DiagnosticCode::ReferenceValueTypeIncompatible
            } else {
                DiagnosticCode::AttributeValueTypeIncompatible
            };
            diagnostics.push(Diagnostic {
                payload: None,
                message: self.value_type_message(value.declaration, &conflict),
                code,
                severity: conflict.severity,
                origin: DiagnosticOrigin::Semantic,
                subject: self.symbol_id(value.declaration),
                location: DiagnosticLocation {
                    document: writer::document_identity(self, document).into(),
                    range: document_range(&self.storage, document, &value.span)?,
                },
                related: if reference_value {
                    Box::from([self.related_declaration(
                        value.declaration,
                        "Receiving feature declared here.",
                    )?])
                } else {
                    Box::default()
                },
            });
        }

        for (index, reference) in self.storage.references.iter().enumerate() {
            if reference.kind != ReferenceKind::AssignTarget {
                continue;
            }
            let source = self
                .storage
                .declaration(reference.source)
                .ok_or(ResolutionError::InvalidStorage)?;
            if source.document != document {
                continue;
            }
            let id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            // Only a settled target carries a type to judge. An unresolved or ambiguous left-hand
            // side is already its own published diagnostic.
            let Some(ResolutionStatus::Resolved(target)) = self.resolution.outcome(id) else {
                continue;
            };
            let Some(conflict) = self.value_type_conflict(reference.source, target) else {
                continue;
            };
            let code = DiagnosticCode::AssignmentValueIncompatible;
            diagnostics.push(Diagnostic {
                payload: None,
                message: self.value_type_message(target, &conflict),
                code,
                severity: DiagnosticSeverity::Warning,
                origin: DiagnosticOrigin::Semantic,
                subject: self.symbol_id(reference.source),
                location: DiagnosticLocation {
                    document: writer::document_identity(self, document).into(),
                    range: document_range(&self.storage, document, &source.span)?,
                },
                related: Box::from([
                    self.related_declaration(target, conformance::RELATED_DECLARED)?
                ]),
            });
        }
        Ok(())
    }

    /// Reports an assignment whose referent cannot have time-varying values.
    ///
    /// SysML `validateAssignmentActionUsage` is `referent <> null implies
    /// referent.featureTarget.isVariable`. The referent is the settled `AssignTarget` reference
    /// (a qualified or dotted target already resolves to its featureTarget), and `isVariable` is
    /// the canonical [`crate::index::types::TypeIndex::feature_is_variable`] fact. A target that
    /// is unresolved, ambiguous, not a Feature, or whose variability depends on an unresolved
    /// library anchor is left unanswered rather than reported.
    pub(crate) fn collect_assignment_time_variation(
        &self,
        document: DocumentIdx,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        for (index, reference) in self.storage.references.iter().enumerate() {
            if reference.kind != ReferenceKind::AssignTarget {
                continue;
            }
            let source = self
                .storage
                .declaration(reference.source)
                .ok_or(ResolutionError::InvalidStorage)?;
            if source.document != document {
                continue;
            }
            let id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            let Some(ResolutionStatus::Resolved(target)) = self.resolution.outcome(id) else {
                continue;
            };
            if !matches!(
                self.types.feature_is_variable(&self.storage, target),
                Some(crate::index::types::UsageTimeVariationOutcome::Resolved(
                    false
                ))
            ) {
                continue;
            }
            diagnostics.push(Diagnostic {
                payload: None,
                message: DiagnosticCode::AssignmentTargetNotTimeVarying
                    .describe()
                    .into(),
                code: DiagnosticCode::AssignmentTargetNotTimeVarying,
                severity: DiagnosticSeverity::Warning,
                origin: DiagnosticOrigin::Semantic,
                subject: self.symbol_id(reference.source),
                location: DiagnosticLocation {
                    document: writer::document_identity(self, document).into(),
                    range: document_range(&self.storage, document, &source.span)?,
                },
                related: Box::from([
                    self.related_declaration(target, conformance::RELATED_DECLARED)?
                ]),
            });
        }
        Ok(())
    }

    /// Whether an expression's static result (or literal value) conflicts with the receiver.
    /// Static results do not require a constant value. Unavailable static typing falls back
    /// to the existing literal/value compatibility policy; missing inputs are not faults.
    fn value_type_conflict(
        &self,
        expression: DeclarationId,
        receiver: DeclarationId,
    ) -> Option<ValueTypeConflict> {
        let value_expression = self.value_expression(expression).unwrap_or(expression);
        let row = self
            .resolved_expressions
            .body(expression)
            .or_else(|| self.resolved_expressions.body(value_expression));
        if let Some(row) = row {
            if self.is_reference_value_receiver(receiver) {
                let structural = row
                    .root
                    .and_then(|root| self.reference_expression_conflict(row, root, receiver));
                let typed = match &row.result_typing {
                    crate::expression::RawResultTyping::Resolved(actual) => {
                        self.static_value_type_conflict(actual, receiver)
                    }
                    _ => None,
                };
                if let Some(conflict) = more_severe(structural, typed) {
                    return Some(conflict);
                }
            }
            let root = row
                .root
                .and_then(|root| row.nodes.get(root as usize))
                .map(|node| &node.kind);
            use crate::expression::RawExpressionNodeKind::Literal;
            if matches!(root, Some(Literal(EvaluatedScalar::Quantity { .. })))
                && self
                    .expressions
                    .units(value_expression)
                    .iter()
                    .any(|unit| matches!(unit.outcome, UnitOutcome::Resolved { .. }))
            {
                if let Some((expected, _)) = self
                    .types
                    .effective_types(receiver)
                    .iter()
                    .find(|(target, _)| self.is_scalar_datatype(*target))
                {
                    return Some(ValueTypeConflict {
                        severity: DiagnosticSeverity::Error,
                        actual: ValueType::MeasuredQuantity,
                        expected: *expected,
                    });
                }
            }
            let literal = matches!(root, Some(Literal(_)));
            if !literal {
                if let crate::index::expression_typing::RawResultTyping::Resolved(actual) =
                    &row.result_typing
                {
                    // This diagnostic's static policy covers scalar datatype bindings.
                    // Structural/unit bindings need intersection and measurement semantics,
                    // not a directional test of their declared nominal result types.
                    // Defaults are FeatureValues too: their result must satisfy the receiving
                    // feature's type even though invocation decides whether they are applied.
                    let mut declared = self
                        .types
                        .effective_types(receiver)
                        .iter()
                        .filter(|(target, _)| self.is_scalar_datatype(*target))
                        .peekable();
                    if declared.peek().is_some() {
                        let mut narrowing = None;
                        for (target, _) in declared {
                            if actual
                                .iter()
                                .any(|actual| conforms(&self.types, *actual, *target))
                            {
                                continue;
                            }
                            if !actual
                                .iter()
                                .any(|actual| conforms(&self.types, *target, *actual))
                            {
                                return Some(ValueTypeConflict {
                                    severity: DiagnosticSeverity::Error,
                                    actual: ValueType::Types(actual.clone()),
                                    expected: *target,
                                });
                            }
                            narrowing.get_or_insert(*target);
                        }
                        // A broader numeric result does not prove an invalid value. Library
                        // constraints can establish Natural/Positive refinements that this
                        // nominal checker does not yet prove; report that uncertainty as a warning.
                        return narrowing.map(|expected| ValueTypeConflict {
                            severity: DiagnosticSeverity::Warning,
                            actual: ValueType::Types(actual.clone()),
                            expected,
                        });
                    }
                }
            }
        }
        let value = self.evaluated_value(expression)?;
        let value_type = self.expressions.scalar_type(&value)?;
        let (expected, _) = self
            .types
            .effective_types(receiver)
            .iter()
            .find(|(target, _)| !comparable(&self.types, *target, value_type))?;
        // Effective typings are simultaneous constraints. A broad inherited type such as
        // Anything must not make an incompatible, more specific typing disappear.
        Some(ValueTypeConflict {
            severity: DiagnosticSeverity::Error,
            actual: ValueType::Types(Box::new([value_type])),
            expected: *expected,
        })
    }

    fn value_type_message(
        &self,
        receiver: DeclarationId,
        conflict: &ValueTypeConflict,
    ) -> Box<str> {
        let receiver = self
            .effective_name(receiver)
            .or_else(|| self.effective_short_name(receiver))
            .map(|name| format!("feature '{name}'"))
            .unwrap_or_else(|| "the receiving feature".into());
        let expected = self
            .symbol_id(conflict.expected)
            .and_then(|ty| self.symbol_element_qualified_name(ty));
        let actual = match &conflict.actual {
            ValueType::Types(types) => {
                // Every type or none: naming only the named ones would present part of the
                // value's type as all of it.
                let names = types
                    .iter()
                    .map(|ty| {
                        self.symbol_id(*ty)
                            .and_then(|ty| self.symbol_element_qualified_name(ty))
                    })
                    .collect::<Option<Vec<_>>>()
                    .filter(|names| !names.is_empty());
                names.map(|names| format!("has type {}", names.join(" & ")))
            }
            ValueType::MeasuredQuantity => Some("is a measured quantity".into()),
        };
        // A warning is a conflict this check could not rule out, not one it proved.
        if conflict.severity == DiagnosticSeverity::Warning {
            return match (actual, expected) {
                (Some(actual), Some(expected)) => format!(
                    "The value {actual}, which is not proven to conform to {expected}, as \
                     {receiver} expects."
                )
                .into(),
                (_, Some(expected)) => format!(
                    "The value is not proven to conform to {expected}, as {receiver} expects."
                )
                .into(),
                (_, None) => {
                    format!("The value is not proven to be compatible with {receiver}.").into()
                }
            };
        }
        match (actual, expected) {
            (Some(actual), Some(expected)) => {
                format!("The value {actual}, but {receiver} expects {expected}.").into()
            }
            (Some(actual), None) => {
                format!("The value {actual}, which is incompatible with {receiver}.").into()
            }
            (None, Some(expected)) => {
                format!("The value is incompatible with {receiver}, which expects {expected}.")
                    .into()
            }
            (None, None) => format!("The value is incompatible with {receiver}.").into(),
        }
    }

    fn is_scalar_datatype(&self, target: DeclarationId) -> bool {
        let anchors = &self.expressions.anchors;
        [
            anchors.boolean,
            anchors.string,
            anchors.real,
            anchors.integer,
        ]
        .into_iter()
        .flatten()
        .any(|anchor| conforms(&self.types, target, anchor))
    }

    fn is_reference_value_receiver(&self, receiver: DeclarationId) -> bool {
        let reference = self
            .storage
            .declaration(receiver)
            .is_some_and(|declaration| declaration.kind == DeclarationKind::ReferenceUsage)
            || self
                .storage
                .declaration_facts(receiver)
                .is_some_and(|facts| facts.modifiers.reference);
        // Datatype bindings retain the scalar refinement and measurement policies below.
        reference
            && !self
                .types
                .effective_types(receiver)
                .iter()
                .any(|(target, _)| {
                    self.kind_of(*target)
                        .is_some_and(|kind| element_kind(kind).conforms_to(ElementKind::DataType))
                })
    }

    /// Compare a reference in its canonical featuring context, including inherited self.
    /// Unsettled inputs retain their existing resolution diagnostics.
    pub(crate) fn reference_value_type_conflict(
        &self,
        actual: DeclarationId,
        receiver: DeclarationId,
        context: crate::index::expression_typing::ReferenceContext,
        reference: Option<AuthoredReferenceId>,
    ) -> Option<DiagnosticSeverity> {
        self.reference_value_type_finding(actual, receiver, context, reference)
            .map(|conflict| conflict.severity)
    }

    fn reference_value_type_finding(
        &self,
        actual: DeclarationId,
        receiver: DeclarationId,
        context: crate::index::expression_typing::ReferenceContext,
        reference: Option<AuthoredReferenceId>,
    ) -> Option<ValueTypeConflict> {
        if self.specialization_hierarchy_is_unsettled(actual) {
            return None;
        }
        let types = crate::index::expression_typing::reference_result_types(
            self, context, actual, reference,
        );
        self.static_value_type_conflict(&types, receiver)
    }

    fn reference_expression_conflict(
        &self,
        row: &crate::expression::ResolvedExpressionRow,
        node: u32,
        receiver: DeclarationId,
    ) -> Option<ValueTypeConflict> {
        use crate::expression::RawExpressionNodeKind;
        match row.nodes.get(node as usize).map(|node| &node.kind) {
            Some(RawExpressionNodeKind::FeatureReference {
                target: Some(target),
                reference,
                ..
            }) => {
                let expression = self.value_expression(receiver)?;
                self.reference_value_type_finding(
                    *target,
                    receiver,
                    crate::index::expression_typing::ReferenceContext::Authored(expression),
                    *reference,
                )
            }
            Some(RawExpressionNodeKind::Sequence { elements }) => elements
                .iter()
                .map(|element| self.reference_expression_conflict(row, *element, receiver))
                .fold(None, more_severe),
            Some(RawExpressionNodeKind::Literal(value)) => self
                .expressions
                .scalar_type(value)
                .and_then(|actual| self.static_value_type_conflict(&[actual], receiver)),
            _ => None,
        }
    }

    /// Expression result types are simultaneous constraints, as are the receiver's effective
    /// types. Sequence elements are checked individually rather than treating a union of their
    /// types as an intersection.
    ///
    /// A FeatureValue binds its feature to the expression result, so both identify the same
    /// things (KerML 8.4.4.11, 8.3.4.5.2). Such a binding is only meaningful when the declared
    /// co-domains overlap (KerML 7.4.6.1), and no validation constraint requires the value's type
    /// to conform. A value whose types provably share no instance with an expected type is an
    /// error. Anything else that does not conform -- narrowing to a specialization, or a
    /// classifier with no specialization path that could still classify the same instance --
    /// is reported as a warning, as for unproven scalar refinements.
    fn static_value_type_conflict(
        &self,
        actual: &[DeclarationId],
        receiver: DeclarationId,
    ) -> Option<ValueTypeConflict> {
        if actual.is_empty()
            || self.specialization_hierarchy_is_unsettled(receiver)
            || actual
                .iter()
                .any(|actual| self.specialization_hierarchy_is_unsettled(*actual))
        {
            return None;
        }
        let mut warning = None;
        for (expected, _) in self.types.effective_types(receiver).iter() {
            if !actual.iter().all(|actual| {
                self.conformance(
                    *actual,
                    *expected,
                    crate::SpecializationScope::AnySpecialization,
                ) == crate::Conformance::DoesNotConform
            }) {
                continue;
            }
            // The value's types are simultaneous constraints: one of them disjoint from the
            // expected type is enough to rule out every shared instance.
            if actual
                .iter()
                .any(|actual| self.types_are_disjoint(*actual, *expected))
            {
                return Some(ValueTypeConflict {
                    severity: DiagnosticSeverity::Error,
                    actual: ValueType::Types(actual.into()),
                    expected: *expected,
                });
            }
            warning.get_or_insert(*expected);
        }
        warning.map(|expected| ValueTypeConflict {
            severity: DiagnosticSeverity::Warning,
            actual: ValueType::Types(actual.into()),
            expected,
        })
    }

    /// Whether two types provably share no instance: a class and a data type (KerML 7.4.6.1),
    /// or types under an authored disjoining (KerML 7.3.2.5), which their specializations inherit.
    fn types_are_disjoint(&self, left: DeclarationId, right: DeclarationId) -> bool {
        let class_or_data = |id: DeclarationId| {
            self.kind_of(id).and_then(|kind| {
                let kind = element_kind(kind);
                if kind.conforms_to(ElementKind::DataType) {
                    Some(true)
                } else if kind.conforms_to(ElementKind::Class) {
                    Some(false)
                } else {
                    None
                }
            })
        };
        if let (Some(left), Some(right)) = (class_or_data(left), class_or_data(right)) {
            if left != right {
                return true;
            }
        }
        let conforms = |specific: DeclarationId, general: DeclarationId| {
            self.conformance(
                specific,
                general,
                crate::SpecializationScope::AnySpecialization,
            ) == crate::Conformance::Conforms
        };
        let disjoint_from = |specific: DeclarationId, other: DeclarationId| {
            std::iter::once(specific)
                .chain(
                    self.types
                        .specialization()
                        .entries(specific)
                        .iter()
                        .map(|(general, _)| *general),
                )
                .any(|general| {
                    self.types
                        .operands_of(general, crate::index::types::SetOperator::Disjoint)
                        .any(|target| conforms(other, target))
                })
        };
        disjoint_from(left, right) || disjoint_from(right, left)
    }

    /// Reports unit tokens that name no unit, name several, or name one of the wrong dimension.
    pub(crate) fn collect_unit_conformance(
        &self,
        document: DocumentIdx,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        for unit in self.expressions.all_units().iter() {
            if unit.document != document {
                continue;
            }
            let location = DiagnosticLocation {
                document: writer::document_identity(self, document).into(),
                range: document_range(&self.storage, document, &unit.span)?,
            };
            match &unit.outcome {
                UnitOutcome::UnknownSymbol => diagnostics.push(Diagnostic {
                    payload: None,
                    message: DiagnosticCode::UnknownUnitSymbol.describe().into(),
                    code: DiagnosticCode::UnknownUnitSymbol,
                    severity: DiagnosticSeverity::Warning,
                    origin: DiagnosticOrigin::Semantic,
                    subject: self.symbol_id(unit.declaration),
                    location,
                    related: Box::default(),
                }),
                UnitOutcome::Ambiguous(candidates) => {
                    let mut related = Vec::with_capacity(candidates.len());
                    for candidate in candidates.iter() {
                        related.push(self.related_declaration(*candidate, RELATED_UNIT_CANDIDATE)?);
                    }
                    diagnostics.push(Diagnostic {
                        payload: None,
                        message: DiagnosticCode::AmbiguousUnitSymbol.describe().into(),
                        code: DiagnosticCode::AmbiguousUnitSymbol,
                        severity: DiagnosticSeverity::Warning,
                        origin: DiagnosticOrigin::Semantic,
                        subject: self.symbol_id(unit.declaration),
                        location,
                        related: related.into_boxed_slice(),
                    });
                }
                // A unit this layer cannot decode, and a publication with no catalog to decode it
                // against, are published states rather than faults in the model: the first is a
                // parser contract this engine does not extend, the second an input the workspace
                // did not supply.
                UnitOutcome::UnsupportedExpression | UnitOutcome::CatalogUnavailable => {}
                UnitOutcome::Unresolved => {}
                UnitOutcome::Resolved {
                    unit: resolved_unit,
                    dimensions,
                } => {
                    let receiver = self
                        .storage
                        .declaration_facts(unit.declaration)
                        .filter(|facts| facts.expression_result.is_some())
                        .and_then(|_| self.storage.declaration(unit.declaration))
                        .and_then(|declaration| declaration.owner)
                        .unwrap_or(unit.declaration);
                    let RequiredMeasurement::Required(expected) =
                        self.expressions.required_measurement(receiver)
                    else {
                        continue;
                    };
                    // Only a value that is itself a quantity is measured by this token. An
                    // expression that merely mentions a unit somewhere -- `mass > 0 [kg]` -- states
                    // a comparison, not the feature's own value.
                    if !matches!(
                        self.evaluated_value(unit.declaration),
                        Some(EvaluatedScalar::Quantity { .. })
                    ) {
                        continue;
                    }
                    if dimensions.iter().any(|dimension| {
                        expected
                            .iter()
                            .any(|want| conforms(&self.types, *dimension, *want))
                    }) {
                        continue;
                    }
                    if self.has_documented_standard_unit_compatibility(
                        *resolved_unit,
                        dimensions,
                        expected,
                    ) {
                        continue;
                    }
                    let mut related = Vec::with_capacity(expected.len());
                    for want in expected.iter() {
                        related.push(self.related_declaration(*want, RELATED_EXPECTED_DIMENSION)?);
                    }
                    diagnostics.push(Diagnostic {
                        payload: None,
                        message: DiagnosticCode::IncompatibleUnitDimension.describe().into(),
                        code: DiagnosticCode::IncompatibleUnitDimension,
                        severity: DiagnosticSeverity::Warning,
                        origin: DiagnosticOrigin::Semantic,
                        subject: self.symbol_id(receiver),
                        location,
                        related: related.into_boxed_slice(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Recognize the pinned library's documented uses that its nominal types do not express.
    /// The resolved unit and its nominal type are preserved in the semantic model.
    fn has_documented_standard_unit_compatibility(
        &self,
        unit: DeclarationId,
        actual: &[DeclarationId],
        expected: &[DeclarationId],
    ) -> bool {
        let ([actual], [expected]) = (actual, expected) else {
            return false;
        };
        let is_standard = |id, package, member| {
            self.storage.declaration(id).is_some_and(|declaration| {
                self.storage
                    .document(declaration.document)
                    .is_some_and(|document| {
                        document.role == source_identity::SourceRole::StandardLibrary
                    })
                    && declaration
                        .name
                        .resolved()
                        .and_then(|name| self.storage.symbol(name))
                        == Some(member)
                    && owner_path_matches(&self.storage, declaration.owner, &[package])
            })
        };
        // Standard volt typing (issue #519).
        (is_standard(unit, "SI", "volt")
            && is_standard(*actual, "ISQElectromagnetism", "ElectricPotentialUnit")
            && is_standard(*expected, "ISQElectromagnetism", "ElectricPotentialDifferenceUnit"))
            // ISQThermodynamics documents °C for the difference from the ice point.
            || (is_standard(unit, "SI", "degree celsius (temperature difference)")
                && is_standard(*actual, "ISQ", "TemperatureDifferenceUnit")
                && is_standard(*expected, "ISQThermodynamics", "CelsiusTemperatureUnit"))
    }

    /// Reports constraint bodies and view filters that evaluate to something other than a Boolean.
    ///
    /// Both rules read settled facts rather than the authored text. A constraint body is judged by
    /// its folded value, or when it does not fold by its resolved tree's [`BooleanResult`]; a view
    /// filter only by its folded value. Anything left undecided is not reported, so a limit of the
    /// evaluator never becomes a fault in the model.
    pub(crate) fn collect_boolean_expressions(
        &self,
        document: DocumentIdx,
        declared: &[DeclarationId],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        for id in declared.iter().copied() {
            let declaration = self
                .storage
                .declaration(id)
                .ok_or(ResolutionError::InvalidStorage)?;
            if !states_a_constraint(declaration.kind) || !self.condition_is_non_boolean(id) {
                continue;
            }
            diagnostics.push(self.declaration_diagnostic(
                id,
                DiagnosticCode::NonBooleanConstraintExpression,
                DiagnosticSeverity::Warning,
            )?);
        }

        for filter in self.expressions.filters().iter() {
            if filter.document != document {
                continue;
            }
            // Every form is an ElementFilterMembership, whose condition must be model-level
            // evaluable; only a settled `NotEvaluable` is reported.
            if crate::index::expressions::model_level_evaluability(
                &self.storage,
                &self.types,
                &self.expressions.anchors,
                &filter.evaluability,
            ) == crate::index::expressions::ModelLevelEvaluability::NotEvaluable
            {
                let code = DiagnosticCode::FilterConditionNotModelLevelEvaluable;
                diagnostics.push(Diagnostic {
                    payload: None,
                    message: code.describe().into(),
                    code,
                    severity: DiagnosticSeverity::Warning,
                    origin: DiagnosticOrigin::Semantic,
                    subject: self.symbol_id(filter.owner),
                    location: DiagnosticLocation {
                        document: writer::document_identity(self, document).into(),
                        range: document_range(&self.storage, document, &filter.span)?,
                    },
                    related: Box::default(),
                });
            }
            // A view filter and a package-level import filter are the same Boolean question at two
            // sites, and each keeps its own code because a consumer suppresses them separately.
            let code = match filter.form {
                FilterForm::View => DiagnosticCode::NonBooleanViewFilter,
                FilterForm::PackageImport => DiagnosticCode::InvalidImportFilter,
                FilterForm::Rendering => continue,
            };
            let Some(value) = filter.state.value() else {
                continue;
            };
            if matches!(value, EvaluatedScalar::Boolean(_)) {
                continue;
            }
            diagnostics.push(Diagnostic {
                payload: None,
                message: code.describe().into(),
                code,
                severity: DiagnosticSeverity::Warning,
                origin: DiagnosticOrigin::Semantic,
                subject: self.symbol_id(filter.owner),
                location: DiagnosticLocation {
                    document: writer::document_identity(self, document).into(),
                    range: document_range(&self.storage, document, &filter.span)?,
                },
                related: Box::default(),
            });
        }
        Ok(())
    }

    /// KerML 8.3.4.8.8 `validateInvocationExpressionParameterRedefinition` /
    /// `validateInvocationExpressionNoDuplicateParameterRedefinition` and KerML 8.3.4.8.3
    /// `validateConstructorExpressionNoDuplicateFeatureRedefinition` over named arguments.
    ///
    /// A named argument's Feature owns the authored Redefinition of the parameter it names, which
    /// resolves among the members of the instantiated type. For an invocation that target must be
    /// an input (`in`/`inout`) parameter; two arguments of one container must not redefine the
    /// same target. A positional argument's redefinition is implied by its position
    /// (`checkFeatureParameterRedefinition`), which this publication does not derive, so it is
    /// left unanswered, as is a named argument whose parameter did not settle.
    pub(crate) fn collect_instantiation_argument_redefinitions(
        &self,
        document: DocumentIdx,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        use crate::lower::facts::InstantiationForm;
        let mut parameters = std::collections::BTreeMap::new();
        for (index, reference) in self.storage.references.iter().enumerate() {
            if reference.kind == ReferenceKind::Redefinition
                && crate::resolve::root_narrowing(reference).is_some()
            {
                let id = AuthoredReferenceId::from_index(index)
                    .map_err(|_| ResolutionError::Capacity)?;
                parameters.insert(reference.source, id);
            }
        }
        let mut bound: std::collections::BTreeSet<(DeclarationId, DeclarationId)> =
            std::collections::BTreeSet::new();
        for (index, declaration) in self.storage.declarations.iter().enumerate() {
            if declaration.document != document {
                continue;
            }
            let Some(argument) = self.storage.declaration_facts[index].instantiation_argument
            else {
                continue;
            };
            if !argument.named {
                continue;
            }
            let id = DeclarationId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            let (Some(container), Some(reference)) = (declaration.owner, parameters.get(&id))
            else {
                return Err(ResolutionError::InvalidStorage);
            };
            let Some(ResolutionStatus::Resolved(parameter)) = self.resolution.outcome(*reference)
            else {
                continue;
            };
            let code = if argument.form == InstantiationForm::Invocation
                && !matches!(
                    crate::model::element_kind::effective_direction(
                        self.effective_membership_role(parameter),
                        self.storage
                            .declaration_facts(parameter)
                            .and_then(|facts| facts.direction),
                    ),
                    Some(ParameterDirection::In) | Some(ParameterDirection::InOut)
                ) {
                DiagnosticCode::InvocationArgumentRedefinesNoParameter
            } else if !bound.insert((container, parameter)) {
                match argument.form {
                    InstantiationForm::Invocation => {
                        DiagnosticCode::InvocationDuplicateParameterRedefinition
                    }
                    InstantiationForm::Constructor => {
                        DiagnosticCode::ConstructorDuplicateFeatureRedefinition
                    }
                }
            } else {
                continue;
            };
            diagnostics.push(Diagnostic {
                payload: None,
                message: code.describe().into(),
                code,
                severity: DiagnosticSeverity::Warning,
                origin: DiagnosticOrigin::Semantic,
                subject: self.symbol_id(id),
                location: DiagnosticLocation {
                    document: writer::document_identity(self, document).into(),
                    range: document_range(&self.storage, document, &declaration.span)?,
                },
                related: Box::from([
                    self.related_declaration(parameter, conformance::RELATED_DECLARED)?
                ]),
            });
        }
        Ok(())
    }

    /// KerML 8.3.4.8.5 `validateFeatureReferenceExpressionReferentIsFeature`: the referent of a
    /// `FeatureReferenceExpression` is a Feature.
    ///
    /// Only an `ExpressionOperand` lowered in feature-reference position
    /// ([`ExpressionOperandRole::FeatureReference`]) is such an expression; the operand of `meta`,
    /// a `->f g` function reference and an `accept T` payload type legitimately name other
    /// elements. An unresolved or ambiguous referent is its own diagnostic and is left unanswered.
    pub(crate) fn collect_feature_reference_referents(
        &self,
        document: DocumentIdx,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        for (index, reference) in self.storage.references.iter().enumerate() {
            if reference.kind != ReferenceKind::ExpressionOperand
                || reference.flags.operand_role != Some(ExpressionOperandRole::FeatureReference)
                || reference.target.document != document
            {
                continue;
            }
            let id =
                AuthoredReferenceId::from_index(index).map_err(|_| ResolutionError::Capacity)?;
            let Some(ResolutionStatus::Resolved(target)) = self.resolution.outcome(id) else {
                continue;
            };
            let Some(kind) = self.kind_of(target).map(element_kind) else {
                return Err(ResolutionError::InvalidStorage);
            };
            if kind.conforms_to(ElementKind::Feature) {
                continue;
            }
            diagnostics.push(Diagnostic {
                payload: None,
                message: DiagnosticCode::FeatureReferenceReferentNotFeature
                    .describe()
                    .into(),
                code: DiagnosticCode::FeatureReferenceReferentNotFeature,
                severity: DiagnosticSeverity::Warning,
                origin: DiagnosticOrigin::Semantic,
                subject: self.symbol_id(reference.source),
                location: DiagnosticLocation {
                    document: writer::document_identity(self, document).into(),
                    range: document_range(&self.storage, document, &reference.span)?,
                },
                related: Box::from([
                    self.related_declaration(target, conformance::RELATED_DECLARED)?
                ]),
            });
        }
        Ok(())
    }

    /// KerML 8.3.4.8.8 `validateInvocationExpressionInstantiatedType`: the instantiated type of
    /// an invocation is a Behavior, or a Feature typed by a Behavior.
    ///
    /// A Feature callee's types are its canonical non-redundant type set
    /// ([`TypeIndex::feature_types`], the Pilot's `Feature::type`). The Pilot additionally requires
    /// that set to be a single type; this rule accepts any set containing a Behavior. A Feature
    /// callee with no settled type -- an unresolved typing, or the implied library typing of an
    /// untyped step when the library is not admitted -- is left unanswered rather than reported.
    pub(crate) fn collect_invocation_instantiated_types(
        &self,
        document: DocumentIdx,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        for invocation in self.expressions.invocations().iter() {
            if invocation.document != document {
                continue;
            }
            let Some(kind) = self.kind_of(invocation.callee).map(element_kind) else {
                return Err(ResolutionError::InvalidStorage);
            };
            if kind.conforms_to(ElementKind::Behavior) {
                continue;
            }
            if kind.conforms_to(ElementKind::Feature) {
                if self.specialization_hierarchy_is_unsettled(invocation.callee) {
                    continue;
                }
                let types = self.types.feature_types(invocation.callee);
                if types.is_empty()
                    || types.iter().any(|general| {
                        self.kind_of(*general).is_some_and(|kind| {
                            element_kind(kind).conforms_to(ElementKind::Behavior)
                        })
                    })
                {
                    continue;
                }
            }
            diagnostics.push(Diagnostic {
                payload: None,
                message: DiagnosticCode::InvocationInstantiatedTypeNotBehavior
                    .describe()
                    .into(),
                code: DiagnosticCode::InvocationInstantiatedTypeNotBehavior,
                severity: DiagnosticSeverity::Warning,
                origin: DiagnosticOrigin::Semantic,
                subject: self.symbol_id(invocation.declaration),
                location: DiagnosticLocation {
                    document: writer::document_identity(self, document).into(),
                    range: document_range(&self.storage, document, &invocation.span)?,
                },
                related: Box::from([self.related_declaration(invocation.callee, RELATED_CALLEE)?]),
            });
        }
        Ok(())
    }

    /// SysML 8.3.17.17 `validateTriggerInvocationExpressionWhenArgument`, `...AtArgument` and
    /// `...AfterArgument`: the argument of a `when` trigger is Boolean, of an `at` trigger a
    /// `Time::TimeInstantValue`, of an `after` trigger an `ISQBase::DurationValue`.
    ///
    /// The argument's result type is known for a literal (its `LiteralExpression` type) and for a
    /// feature reference (the settled feature's canonical types). Any other argument -- a quantity
    /// with a unit, an operator, an invocation -- has a result type this publication does not
    /// derive, and is left unanswered, as is a reference that did not settle, a feature whose
    /// types or specializations did not, and a library type this publication does not admit.
    pub(crate) fn collect_trigger_invocation_arguments(
        &self,
        document: DocumentIdx,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        use crate::lower::facts::LiteralKind;
        use crate::lower::facts::TriggerArgument;
        use crate::lower::facts::TriggerInvocationKind;
        use crate::resolve::implied::resolve_library_specialization_anchor;
        use crate::resolve::implied::LibrarySpecializationAnchor;
        let triggers = self
            .storage
            .trigger_invocations
            .iter()
            .filter(|trigger| {
                self.storage
                    .declaration(trigger.expression)
                    .is_some_and(|declaration| declaration.document == document)
            })
            .collect::<Vec<_>>();
        if triggers.is_empty() {
            return Ok(());
        }
        let anchor = |path| match resolve_library_specialization_anchor(&self.storage, path) {
            LibrarySpecializationAnchor::Resolved(anchor) => Some(anchor),
            LibrarySpecializationAnchor::Missing | LibrarySpecializationAnchor::Ambiguous(_) => {
                None
            }
        };
        let boolean = anchor("ScalarValues::Boolean");
        let time_instant = anchor("Time::TimeInstantValue");
        let duration = anchor("ISQBase::DurationValue");
        for trigger in triggers {
            let trigger_kind = self
                .storage
                .declaration_facts(trigger.expression)
                .and_then(|facts| facts.trigger_kind)
                .ok_or(ResolutionError::InvalidStorage)?;
            let (expected, code) = match trigger_kind {
                TriggerInvocationKind::When => {
                    (boolean, DiagnosticCode::TriggerWhenArgumentNotBoolean)
                }
                TriggerInvocationKind::At => (
                    time_instant,
                    DiagnosticCode::TriggerAtArgumentNotTimeInstant,
                ),
                TriggerInvocationKind::After => {
                    (duration, DiagnosticCode::TriggerAfterArgumentNotDuration)
                }
            };
            let conforms = match trigger.argument {
                // A Boolean literal is a `LiteralBoolean`; no other literal's type is Boolean, a
                // time instant or a duration, whatever the library admits.
                TriggerArgument::Literal(kind) => Some(
                    kind == LiteralKind::Boolean && trigger_kind == TriggerInvocationKind::When,
                ),
                TriggerArgument::FeatureReference(reference) => {
                    match (self.resolution.outcome(reference), expected) {
                        (Some(ResolutionStatus::Resolved(feature)), Some(expected))
                            if self.kind_of(feature).is_some_and(|kind| {
                                element_kind(kind).conforms_to(ElementKind::Feature)
                            }) && !self.specialization_hierarchy_is_unsettled(feature) =>
                        {
                            let types = self.types.feature_types(feature);
                            let mut verdict = if types.is_empty() { None } else { Some(false) };
                            for general in types {
                                match self.conformance(
                                    general,
                                    expected,
                                    crate::SpecializationScope::AnySpecialization,
                                ) {
                                    crate::Conformance::Conforms => {
                                        verdict = Some(true);
                                        break;
                                    }
                                    crate::Conformance::DoesNotConform => {}
                                    crate::Conformance::Indeterminate(_) => verdict = None,
                                }
                            }
                            verdict
                        }
                        _ => None,
                    }
                }
                TriggerArgument::Other => None,
            };
            if conforms == Some(false) {
                diagnostics.push(self.declaration_diagnostic(
                    trigger.expression,
                    code,
                    DiagnosticSeverity::Warning,
                )?);
            }
        }
        Ok(())
    }

    /// Reports a calculation invocation that binds fewer arguments than the callee has parameters.
    pub(crate) fn collect_invocation_arity(
        &self,
        document: DocumentIdx,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(), ResolutionError> {
        for invocation in self.expressions.invocations().iter() {
            if invocation.document != document || invocation.supplied >= invocation.required {
                continue;
            }
            let callee = self
                .storage
                .declaration(invocation.callee)
                .ok_or(ResolutionError::InvalidStorage)?;
            // Only a calculation binds its parameters positionally at the call site. A part or an
            // attribute invoked as a constructor binds its features by name in a body instead, and
            // counting its features as unbound arguments would report every constructor.
            if !matches!(
                callee.kind,
                DeclarationKind::CalcDefinition | DeclarationKind::CalcUsage
            ) {
                continue;
            }
            diagnostics.push(Diagnostic {
                payload: None,
                message: DiagnosticCode::CalculationArgumentsIncomplete
                    .describe()
                    .into(),
                code: DiagnosticCode::CalculationArgumentsIncomplete,
                severity: DiagnosticSeverity::Warning,
                origin: DiagnosticOrigin::Semantic,
                subject: self.symbol_id(invocation.declaration),
                location: DiagnosticLocation {
                    document: writer::document_identity(self, document).into(),
                    range: document_range(&self.storage, document, &invocation.span)?,
                },
                related: Box::from([self.related_declaration(invocation.callee, RELATED_CALLEE)?]),
            });
        }
        Ok(())
    }
}

/// Whether a declaration states a constraint whose expression must be Boolean.
///
/// The definition and usage of a constraint, and the three ways a usage is asserted. A requirement
/// is deliberately absent even though it specialises a constraint: its body states subject,
/// stakeholders and nested requirements rather than one Boolean expression.
pub(crate) fn states_a_constraint(kind: DeclarationKind) -> bool {
    matches!(
        kind,
        DeclarationKind::ConstraintDefinition
            | DeclarationKind::ConstraintUsage
            | DeclarationKind::AssertConstraintUsage
            | DeclarationKind::AssumeConstraintUsage
            | DeclarationKind::RequireConstraintUsage
    )
}

/// The result type a multiplicity `bound` Expression has, relative to `ScalarValues::Integer`
/// (KerML 8.3.4.11.2 `validateMultiplicityRangeBoundResultTypes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MultiplicityBoundResult {
    /// The result specializes `ScalarValues::Integer`.
    Integer,
    /// The result is typed, and none of its types specializes `ScalarValues::Integer`.
    NonInteger,
    /// No result type is derived: an unsupported shape, an unresolved operand, an untyped
    /// referent, or no admitted `ScalarValues::Integer`. Never a verdict.
    Undecided,
}

impl<D> SemanticModel<D> {
    /// The canonical result type of a multiplicity `bound` Expression with a non-literal form: a
    /// lone feature reference is typed by its referent's types; `+`, `-`, `*` and signs over
    /// integer literals and feature references are an Integer when every referent is one.
    pub(crate) fn multiplicity_bound_result(
        &self,
        bound: DeclarationId,
    ) -> Result<MultiplicityBoundResult, ResolutionError> {
        use crate::lower::facts::MultiplicityBoundForm;
        let form = self
            .storage
            .declaration_facts(bound)
            .ok_or(ResolutionError::InvalidStorage)?
            .multiplicity_bound_form;
        let (
            Some(
                form @ (MultiplicityBoundForm::FeatureReference
                | MultiplicityBoundForm::IntegerArithmetic),
            ),
            Some(integer),
        ) = (form, self.expressions.anchors.integer)
        else {
            return Ok(MultiplicityBoundResult::Undecided);
        };
        let mut result = MultiplicityBoundResult::Integer;
        for (id, _) in self.authored_references(bound, &[ReferenceKind::ExpressionOperand]) {
            let Some(ResolutionStatus::Resolved(referent)) = self.resolution.outcome(id) else {
                return Ok(MultiplicityBoundResult::Undecided);
            };
            // A referent that authors no typing, subsetting or redefinition is typed only by
            // implied library defaults (e.g. `attribute n = mRef.flattenedSize;`): its real result
            // type is that of its value, which is not derived here.
            let types = self.types.feature_types(referent);
            if types.is_empty()
                || self
                    .authored_references(
                        referent,
                        &[
                            ReferenceKind::FeatureTyping,
                            ReferenceKind::Subsetting,
                            ReferenceKind::Redefinition,
                            ReferenceKind::References,
                        ],
                    )
                    .is_empty()
            {
                return Ok(MultiplicityBoundResult::Undecided);
            }
            if !types
                .iter()
                .any(|declared| conforms(&self.types, *declared, integer))
            {
                result = MultiplicityBoundResult::NonInteger;
            }
        }
        // Integer arithmetic over a non-Integer operand dispatches to another library function
        // whose result type is not derived here.
        Ok(match (form, result) {
            (MultiplicityBoundForm::IntegerArithmetic, MultiplicityBoundResult::NonInteger) => {
                MultiplicityBoundResult::Undecided
            }
            _ => result,
        })
    }
}

/// The result type of a condition expression relative to `ScalarValues::Boolean`, for the rules
/// that require one: a transition guard (SysML 8.3.18.8
/// `validateTransitionFeatureMembershipGuardExpression`) and a constraint body (KerML 8.3.4.7.2
/// `checkBooleanExpressionSpecialization`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BooleanResult {
    /// The result specializes `ScalarValues::Boolean`.
    Boolean,
    /// The result is typed, and none of its types is comparable with `ScalarValues::Boolean`.
    NonBoolean,
    /// No result type is derived: an unsupported shape, an unresolved operand, an untyped or
    /// behavioral referent, or no admitted `ScalarValues::Boolean`. Never a verdict.
    Undecided,
}

impl<D> SemanticModel<D> {
    /// Whether `declaration`'s condition is non-Boolean: its settled value when it folds to one,
    /// otherwise the result type of its resolved expression tree.
    pub(crate) fn condition_is_non_boolean(&self, declaration: DeclarationId) -> bool {
        match self.evaluated_value(declaration) {
            Some(value) => !matches!(value, EvaluatedScalar::Boolean(_)),
            None => self.boolean_result(declaration) == BooleanResult::NonBoolean,
        }
    }

    /// The canonical result type of `declaration`'s expression body: a literal is typed by its
    /// value; a lone feature reference by its referent's types; a comparison or logical operator
    /// is a Boolean; arithmetic is a non-Boolean when every operand is one, since no
    /// `ScalarFunctions` arithmetic operator returns a Boolean.
    pub(crate) fn boolean_result(&self, declaration: DeclarationId) -> BooleanResult {
        let Some(boolean) = self.expressions.anchors.boolean else {
            return BooleanResult::Undecided;
        };
        let Some(row) = self.resolved_expressions.body(declaration) else {
            return BooleanResult::Undecided;
        };
        match (row.outcome, row.root) {
            (crate::expression::ExpressionOutcome::Resolved, Some(root)) => {
                self.node_boolean_result(&row.nodes, root, boolean)
            }
            _ => BooleanResult::Undecided,
        }
    }

    fn node_boolean_result(
        &self,
        nodes: &[crate::index::resolved_expressions::RawExpressionNode],
        node: u32,
        boolean: DeclarationId,
    ) -> BooleanResult {
        use crate::expression::ExpressionOperator as Op;
        use crate::index::resolved_expressions::RawExpressionNodeKind;
        let Some(node) = nodes.get(node as usize) else {
            return BooleanResult::Undecided;
        };
        match &node.kind {
            RawExpressionNodeKind::Literal(EvaluatedScalar::Boolean(_)) => BooleanResult::Boolean,
            RawExpressionNodeKind::Literal(_) => BooleanResult::NonBoolean,
            RawExpressionNodeKind::FeatureReference {
                target: Some(referent),
                ..
            } => self.referent_boolean_result(*referent, boolean),
            RawExpressionNodeKind::Operator { operator, operands } => match operator {
                Op::Equal
                | Op::NotEqual
                | Op::IdenticalTo
                | Op::NotIdenticalTo
                | Op::Less
                | Op::LessOrEqual
                | Op::Greater
                | Op::GreaterOrEqual
                | Op::And
                | Op::Or
                | Op::Xor
                | Op::Implies
                | Op::Not => BooleanResult::Boolean,
                Op::Add
                | Op::Subtract
                | Op::Multiply
                | Op::Divide
                | Op::Modulo
                | Op::Power
                | Op::Negate => {
                    if operands.iter().all(|operand| {
                        self.node_boolean_result(nodes, *operand, boolean)
                            == BooleanResult::NonBoolean
                    }) {
                        BooleanResult::NonBoolean
                    } else {
                        BooleanResult::Undecided
                    }
                }
            },
            RawExpressionNodeKind::FeatureReference { target: None, .. }
            | RawExpressionNodeKind::Invocation { .. }
            | RawExpressionNodeKind::Sequence { .. }
            | RawExpressionNodeKind::MetaCast { .. }
            | RawExpressionNodeKind::Unsupported { .. } => BooleanResult::Undecided,
        }
    }

    /// The result type of a feature reference, from the types its referent authors. A behavioral
    /// referent (a constraint, calculation or action usage) evaluates to its performance rather
    /// than to a value of its types, and a referent typed only by implied library defaults has the
    /// type of its value, which is not derived here.
    fn referent_boolean_result(
        &self,
        referent: DeclarationId,
        boolean: DeclarationId,
    ) -> BooleanResult {
        let Some(kind) = self.kind_of(referent) else {
            return BooleanResult::Undecided;
        };
        if element_kind(kind).conforms_to(ElementKind::Step) {
            return BooleanResult::Undecided;
        }
        let types = self.types.feature_types(referent);
        if types.is_empty()
            || self
                .authored_references(
                    referent,
                    &[
                        ReferenceKind::FeatureTyping,
                        ReferenceKind::Subsetting,
                        ReferenceKind::Redefinition,
                        ReferenceKind::References,
                    ],
                )
                .is_empty()
        {
            return BooleanResult::Undecided;
        }
        if types
            .iter()
            .any(|declared| conforms(&self.types, *declared, boolean))
        {
            return BooleanResult::Boolean;
        }
        // Effective typings are simultaneous constraints: one type unrelated to Boolean decides
        // the result, while a broad type such as `Anything` alone leaves it open.
        if types
            .iter()
            .any(|declared| !comparable(&self.types, *declared, boolean))
        {
            BooleanResult::NonBoolean
        } else {
            BooleanResult::Undecided
        }
    }
}

/// The more severe of two optional findings: an error outranks a warning.
fn more_severe(
    left: Option<ValueTypeConflict>,
    right: Option<ValueTypeConflict>,
) -> Option<ValueTypeConflict> {
    if left
        .as_ref()
        .is_some_and(|finding| finding.severity == DiagnosticSeverity::Error)
    {
        left
    } else if right
        .as_ref()
        .is_some_and(|finding| finding.severity == DiagnosticSeverity::Error)
    {
        right
    } else {
        left.or(right)
    }
}
