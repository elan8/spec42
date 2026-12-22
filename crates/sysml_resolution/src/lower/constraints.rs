//! Phase 2 lowering — constraints, calculations, expressions, filters, and unit tokens.

use crate::evaluate::classify::classify_filter_predicate;
use crate::evaluate::classify::is_arithmetic_operator;
use crate::evaluate::classify::is_comparison_operator;
use crate::evaluate::classify::is_logical_operator;
use crate::evaluate::classify::is_range_or_coalesce_operator;
use crate::evaluate::classify::is_unary_operator;
use crate::evaluate::fold::quantity_unit_text;
use crate::lower::facts::direction_node_fact;
use crate::lower::facts::multiplicity_facts;
use crate::lower::facts::occurrence_prefix_direction;
use crate::lower::facts::occurrence_prefix_modifiers;
use crate::lower::facts::portion_kind_node_fact;
use crate::lower::facts::AuthoredExpression;
use crate::lower::facts::DeclarationFacts;
use crate::lower::facts::DeclarationModifiers;
use crate::lower::facts::ExpressionGrammar;
use crate::lower::facts::FilterForm;
use crate::lower::facts::PendingReference;
use crate::lower::facts::RelationshipFlags;
use crate::lower::facts::UnsupportedFamily;
use crate::lower::SemanticModelBuilder;
use crate::model::ConstructionError;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::DocumentIdx;
use crate::model::MembershipKind;
use crate::model::ReferenceKind;
use crate::model::Visibility;
use std::sync::Arc;
use sysml_v2_parser::ast::{
    AssertConstraintMember, CalcDef, CalcDefBody, CalcDefBodyElement, CalcUsage as ParserCalcUsage,
    CollectionOperator, CollectionOperatorBody, CollectionOperatorParameterTerminator,
    ConstraintDef, ConstraintDefBody, ConstraintDefBodyElement,
    ConstraintUsage as ParserConstraintUsage, Expression, MembershipKind as ParserMembershipKind,
    Node, RequireConstraint, SequenceExpressionList, TypeCheckKind,
};

use crate::lower::facts::ExpressionOperandRole;

impl SemanticModelBuilder {
    /// Lowers constraint operands through canonical expression and reference owners.
    /// Collection callbacks have their own parameter/member scope. Admitting and resolving
    /// an expression is separate from classifying or evaluating it; unsupported shapes
    /// retain the caller's diagnostic family.
    pub(crate) fn lower_constraint_expression(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        self.note_expression_node(declaration, node);
        match &node.value {
            Expression::LiteralInteger(_)
            | Expression::LiteralReal(_)
            | Expression::LiteralBoolean(_)
            | Expression::LiteralString(_)
            | Expression::Null => self
                .lower_leaf_expression(document, declaration, node)
                .map(drop),
            Expression::MetadataAccess(_) => {
                if !self.lower_metadata_access(document, declaration, node)? {
                    self.push_unsupported(document, family, node.span);
                }
                Ok(())
            }
            Expression::Bracket { base, operands, .. } => {
                self.lower_unit_token(document, declaration, operands)?;
                self.lower_constraint_expression(document, declaration, family, base)
            }
            Expression::Index { base, operands, .. } => {
                self.lower_constraint_expression(document, declaration, family, base)?;
                for element in &operands.value.elements {
                    self.lower_constraint_expression(
                        document,
                        declaration,
                        family,
                        &element.expression,
                    )?;
                }
                Ok(())
            }
            Expression::Select { base, selector } => {
                self.lower_constraint_expression(document, declaration, family, base)?;
                self.push_expression_operand_reference(
                    document,
                    declaration,
                    *selector,
                    ExpressionOperandRole::FeatureChainMember,
                )
            }
            Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => self
                .push_expression_operand_reference(
                    document,
                    declaration,
                    *target,
                    ExpressionOperandRole::FeatureReference,
                ),
            Expression::MemberAccess { .. } => {
                if self
                    .push_member_access_expression(declaration, document, node)?
                    .is_none()
                {
                    self.push_unsupported(document, family, node.span);
                }
                Ok(())
            }
            Expression::Sequence { operands, .. } => {
                // Grouping and comma-list spelling share one production; lowering recurses into
                // each operand either way.
                for element in &operands.value.elements {
                    self.lower_constraint_expression(
                        document,
                        declaration,
                        family,
                        &element.expression,
                    )?;
                }
                Ok(())
            }
            Expression::BodyExpr(body)
                if body.value.parameters.is_empty()
                    && body.value.members.is_empty()
                    && body.value.result.is_some() =>
            {
                self.lower_constraint_expression(
                    document,
                    declaration,
                    family,
                    body.value.result.as_deref().expect("guarded result"),
                )
            }
            Expression::BodyExpr(body) => self.lower_expression_body(document, declaration, body),
            Expression::BinaryOp { op, left, right }
                if is_comparison_operator(op)
                    || is_arithmetic_operator(op)
                    || is_logical_operator(op)
                    || is_range_or_coalesce_operator(op) =>
            {
                self.lower_constraint_expression(document, declaration, family, left)?;
                self.lower_constraint_expression(document, declaration, family, right)
            }
            Expression::Invocation { args, .. } | Expression::Constructor { args, .. } => {
                let entered = self.enter_instantiation(document, declaration, node)?;
                for arg in args {
                    self.lower_constraint_expression(document, declaration, family, &arg.value)?;
                }
                self.leave_instantiation(entered);
                Ok(())
            }
            Expression::CollectionOp {
                base,
                args,
                brace_body,
                ..
            } => {
                self.lower_constraint_expression(document, declaration, family, base)?;
                if let Some(body) = brace_body {
                    self.lower_expression_body(document, declaration, body)?;
                }
                if let Some(function) = function_reference_argument(node) {
                    return self.push_expression_operand_reference(
                        document,
                        declaration,
                        function,
                        ExpressionOperandRole::FunctionReference,
                    );
                }
                for arg in args {
                    self.lower_constraint_expression(document, declaration, family, &arg.value)?;
                }
                Ok(())
            }
            Expression::UnaryOp { op, operand } if is_unary_operator(op) => {
                self.lower_constraint_expression(document, declaration, family, operand)
            }
            Expression::Conditional {
                test,
                then_expr,
                else_expr,
            } => {
                self.lower_constraint_expression(document, declaration, family, test)?;
                self.lower_constraint_expression(document, declaration, family, then_expr)?;
                self.lower_constraint_expression(document, declaration, family, else_expr)
            }
            Expression::TypeCheck {
                operand, type_name, ..
            } => {
                if let Some(operand) = operand {
                    self.lower_constraint_expression(document, declaration, family, operand)?;
                }
                self.push_type_check_target_reference(document, declaration, *type_name)
            }
            Expression::MetaCast { base, metaclass } => {
                if let Some(element) = bare_reference(base) {
                    self.push_expression_operand_reference(
                        document,
                        declaration,
                        element,
                        ExpressionOperandRole::MetadataReference,
                    )?;
                } else {
                    self.lower_constraint_expression(document, declaration, family, base)?;
                }
                self.push_meta_cast_target_reference(document, declaration, *metaclass)
            }
            _ => {
                self.push_unsupported(document, family, node.span);
                Ok(())
            }
        }
    }

    /// Lowers calculation operands and scoped callbacks through the same semantic owners
    /// as constraint expressions. Evaluation support is classified separately.
    pub(crate) fn lower_calc_expression(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        self.note_expression_node(declaration, node);
        match &node.value {
            Expression::LiteralInteger(_)
            | Expression::LiteralReal(_)
            | Expression::LiteralBoolean(_)
            | Expression::LiteralString(_)
            | Expression::Null => self
                .lower_leaf_expression(document, declaration, node)
                .map(drop),
            Expression::MetadataAccess(_) => {
                if !self.lower_metadata_access(document, declaration, node)? {
                    self.push_unsupported(document, family, node.span);
                }
                Ok(())
            }
            Expression::Bracket { base, operands, .. } => {
                self.lower_unit_token(document, declaration, operands)?;
                self.lower_calc_expression(document, declaration, family, base)
            }
            Expression::Index { base, operands, .. } => {
                self.lower_calc_expression(document, declaration, family, base)?;
                for element in &operands.value.elements {
                    self.lower_calc_expression(document, declaration, family, &element.expression)?;
                }
                Ok(())
            }
            Expression::Select { base, selector } => {
                self.lower_calc_expression(document, declaration, family, base)?;
                self.push_expression_operand_reference(
                    document,
                    declaration,
                    *selector,
                    ExpressionOperandRole::FeatureChainMember,
                )
            }
            Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => self
                .push_expression_operand_reference(
                    document,
                    declaration,
                    *target,
                    ExpressionOperandRole::FeatureReference,
                ),
            Expression::MemberAccess { .. } => {
                if self
                    .push_member_access_expression(declaration, document, node)?
                    .is_none()
                {
                    self.push_unsupported(document, family, node.span);
                }
                Ok(())
            }
            Expression::Sequence { operands, .. } => {
                // Grouping and comma-list spelling share one production; lowering recurses into
                // each operand either way.
                for element in &operands.value.elements {
                    self.lower_calc_expression(document, declaration, family, &element.expression)?;
                }
                Ok(())
            }
            Expression::BodyExpr(body)
                if body.value.parameters.is_empty()
                    && body.value.members.is_empty()
                    && body.value.result.is_some() =>
            {
                self.lower_calc_expression(
                    document,
                    declaration,
                    family,
                    body.value.result.as_deref().expect("guarded result"),
                )
            }
            Expression::BodyExpr(body) => self.lower_expression_body(document, declaration, body),
            Expression::BinaryOp { op, left, right }
                if is_arithmetic_operator(op)
                    || is_comparison_operator(op)
                    || is_logical_operator(op)
                    || is_range_or_coalesce_operator(op) =>
            {
                self.lower_calc_expression(document, declaration, family, left)?;
                self.lower_calc_expression(document, declaration, family, right)
            }
            Expression::Invocation { args, .. } | Expression::Constructor { args, .. } => {
                let entered = self.enter_instantiation(document, declaration, node)?;
                for arg in args {
                    self.lower_calc_expression(document, declaration, family, &arg.value)?;
                }
                self.leave_instantiation(entered);
                Ok(())
            }
            Expression::CollectionOp {
                base,
                args,
                brace_body,
                ..
            } => {
                self.lower_calc_expression(document, declaration, family, base)?;
                if let Some(body) = brace_body {
                    self.lower_expression_body(document, declaration, body)?;
                }
                if let Some(function) = function_reference_argument(node) {
                    return self.push_expression_operand_reference(
                        document,
                        declaration,
                        function,
                        ExpressionOperandRole::FunctionReference,
                    );
                }
                for arg in args {
                    self.lower_calc_expression(document, declaration, family, &arg.value)?;
                }
                Ok(())
            }
            Expression::UnaryOp { op, operand } if is_unary_operator(op) => {
                self.lower_calc_expression(document, declaration, family, operand)
            }
            Expression::Conditional {
                test,
                then_expr,
                else_expr,
            } => {
                self.lower_calc_expression(document, declaration, family, test)?;
                self.lower_calc_expression(document, declaration, family, then_expr)?;
                self.lower_calc_expression(document, declaration, family, else_expr)
            }
            Expression::TypeCheck {
                operand, type_name, ..
            } => {
                if let Some(operand) = operand {
                    self.lower_calc_expression(document, declaration, family, operand)?;
                }
                self.push_type_check_target_reference(document, declaration, *type_name)
            }
            Expression::MetaCast { base, metaclass } => {
                if let Some(element) = bare_reference(base) {
                    self.push_expression_operand_reference(
                        document,
                        declaration,
                        element,
                        ExpressionOperandRole::MetadataReference,
                    )?;
                } else {
                    self.lower_calc_expression(document, declaration, family, base)?;
                }
                self.push_meta_cast_target_reference(document, declaration, *metaclass)
            }
            _ => {
                self.push_unsupported(document, family, node.span);
                Ok(())
            }
        }
    }

    /// Lowers a package-level `filter <expr>;` statement's condition (BNF `ElementFilterMember`,
    /// `ast::FilterMember`, see `PackageBodyElement::Filter`), narrowing a recursive import to only
    /// members satisfying the expression. Reuses `lower_constraint_expression`'s operand-resolution
    /// shape as closely as the filter grammar allows: a literal (recognized, no reference), a
    /// feature/feature-chain reference (`Expression::FeatureRef`/`FeatureChainRef`, e.g.
    /// `Safety::isMandatory`, resolved as `ReferenceKind::ExpressionOperand` through the same
    /// `DeclarationDomain::Any` lexical lookup fixed point), a parenthesized wrapper (unwrapped and
    /// recursed into), and a comparison `BinaryOp` (`is_comparison_operator`) whose operands are
    /// recursed into, exactly like `lower_constraint_expression`.
    ///
    /// Two shapes are specific to filter conditions and have no analog in
    /// `lower_constraint_expression`: an `@Name` metadata-classification test
    /// (`Expression::Classification`, e.g. `@Safety`) is resolved as a new
    /// `ReferenceKind::FilterMetadataTest` reference through the same `DeclarationDomain::Type`
    /// lexical lookup fixed point `MetadataAnnotation` uses (`Safety` must name a metadata def);
    /// and a logical `BinaryOp` (`and`/`or`/`xor`/`implies`, `is_logical_operator`) whose operands are recursed
    /// into, alongside comparison operators.
    ///
    /// `declaration` is the enclosing package's own declaration (the filter statement's owner,
    /// sourced directly, no anonymous nested-declaration scope shift -- mirroring
    /// `ExpressionOperand`'s shape). Evaluation of the filter (computing which imported members
    /// actually pass it) is explicitly out of scope for this slice; only the condition's own
    /// references are resolved. Any other expression shape falls through to
    /// `UnsupportedFamily::PackageMember`'s `unsupported_package_member` diagnostic, matching the
    /// unconditional `unsupported_package_member` this statement produced before this slice.
    /// Records the authored unit token of a `value [unit]` quantity literal.
    ///
    /// `unit` is the parser's bracketed unit node, whose span is exactly the token between the
    /// brackets, so a diagnostic about the unit points at the unit and not at the whole literal.
    /// A shape `quantity_unit_text` does not recognise records nothing rather than a guess: the
    /// literal still publishes its value, and no unit fact claims a token that was not written.
    pub(crate) fn lower_unit_token(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        operands: &Node<SequenceExpressionList>,
    ) -> Result<(), ConstructionError> {
        let parsed = Arc::clone(&self.documents[document.index()].parsed);
        let Some(text) = quantity_unit_text(&parsed, &operands.value) else {
            return Ok(());
        };
        let mut names = Vec::new();
        for element in &operands.value.elements {
            unit_reference_names(&element.expression.value, &mut names);
        }
        let mut reference = None;
        for &target in &names {
            let span = parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            let ordinal = self
                .next_reference_ordinals
                .get(&(declaration, ReferenceKind::QuantityUnit))
                .copied()
                .unwrap_or(0);
            self.push_reference(PendingReference {
                source: declaration,
                kind: ReferenceKind::QuantityUnit,
                document,
                local: target,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
            reference = Some(ordinal);
        }
        let single = matches!(
            operands.value.elements.as_slice(),
            [element] if matches!(
                element.expression.value,
                Expression::FeatureRef(_) | Expression::FeatureChainRef(_)
            )
        );
        self.push_unit_token(
            declaration,
            document,
            &text,
            operands.span,
            reference.filter(|_| single),
        )
    }

    /// Lowers one authored `filter` condition: its references, and the classified expression that
    /// lets the barrier settle what it evaluates to.
    pub(crate) fn lower_filter_condition(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        form: FilterForm,
        condition: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        let expression = AuthoredExpression {
            document,
            grammar: ExpressionGrammar::Constraint,
            operand_start: self.expression_operand_offset(owner),
            operand_scope: crate::lower::facts::ExpressionOperandScope::Local,
            node: condition.value.clone(),
        };
        let mut metadata_ordinal = self
            .next_reference_ordinals
            .get(&(owner, ReferenceKind::FilterMetadataTest))
            .copied()
            .unwrap_or(0);
        let predicate = classify_filter_predicate(&condition.value, &mut metadata_ordinal);
        self.push_filter_condition(owner, document, form, condition.span, expression, predicate)?;
        self.lower_filter_expression(document, owner, condition)
    }

    pub(crate) fn lower_filter_expression(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        self.note_expression_node(declaration, node);
        match &node.value {
            Expression::LiteralInteger(_)
            | Expression::LiteralReal(_)
            | Expression::LiteralBoolean(_)
            | Expression::LiteralString(_) => self
                .lower_leaf_expression(document, declaration, node)
                .map(drop),
            Expression::Bracket { base, operands, .. } => {
                self.lower_unit_token(document, declaration, operands)?;
                self.lower_filter_expression(document, declaration, base)
            }
            Expression::Index { base, operands, .. } => {
                self.lower_filter_expression(document, declaration, base)?;
                for element in &operands.value.elements {
                    self.lower_filter_expression(document, declaration, &element.expression)?;
                }
                Ok(())
            }
            Expression::Select { base, selector } => {
                self.lower_filter_expression(document, declaration, base)?;
                self.push_expression_operand_reference(
                    document,
                    declaration,
                    *selector,
                    ExpressionOperandRole::FeatureChainMember,
                )
            }
            Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => self
                .push_expression_operand_reference(
                    document,
                    declaration,
                    *target,
                    ExpressionOperandRole::FeatureReference,
                ),
            Expression::MetadataAccess(_) => {
                if !self.lower_metadata_access(document, declaration, node)? {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span);
                }
                Ok(())
            }
            // `@Type`: the operand-less classification test a filter condition spells.
            Expression::TypeCheck {
                kind: TypeCheckKind::At,
                operand: None,
                type_name: metaclass,
            } => {
                let span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(*metaclass)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                self.push_reference(PendingReference {
                    source: declaration,
                    kind: ReferenceKind::FilterMetadataTest,
                    document,
                    local: *metaclass,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?;
                Ok(())
            }
            Expression::MemberAccess { .. } => {
                if self
                    .push_member_access_expression(declaration, document, node)?
                    .is_none()
                {
                    self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span);
                }
                Ok(())
            }
            Expression::Sequence { operands, .. } => {
                // Grouping and comma-list spelling share one production; lowering recurses into
                // each operand either way.
                for element in &operands.value.elements {
                    self.lower_filter_expression(document, declaration, &element.expression)?;
                }
                Ok(())
            }
            Expression::BinaryOp { op, left, right }
                if is_comparison_operator(op) || is_logical_operator(op) =>
            {
                self.lower_filter_expression(document, declaration, left)?;
                self.lower_filter_expression(document, declaration, right)
            }
            Expression::Invocation { args, .. } | Expression::Constructor { args, .. } => {
                let entered = self.enter_instantiation(document, declaration, node)?;
                for arg in args {
                    self.lower_filter_expression(document, declaration, &arg.value)?;
                }
                self.leave_instantiation(entered);
                Ok(())
            }
            Expression::CollectionOp {
                base,
                args,
                brace_body,
                ..
            } => {
                self.lower_filter_expression(document, declaration, base)?;
                if let Some(body) = brace_body {
                    self.lower_expression_body(document, declaration, body)?;
                }
                if let Some(function) = function_reference_argument(node) {
                    return self.push_expression_operand_reference(
                        document,
                        declaration,
                        function,
                        ExpressionOperandRole::FunctionReference,
                    );
                }
                for arg in args {
                    self.lower_filter_expression(document, declaration, &arg.value)?;
                }
                Ok(())
            }
            Expression::TypeCheck {
                operand, type_name, ..
            } => {
                if let Some(operand) = operand {
                    self.lower_filter_expression(document, declaration, operand)?;
                }
                self.push_type_check_target_reference(document, declaration, *type_name)
            }
            Expression::MetaCast { base, metaclass } => {
                if let Some(element) = bare_reference(base) {
                    self.push_expression_operand_reference(
                        document,
                        declaration,
                        element,
                        ExpressionOperandRole::MetadataReference,
                    )?;
                } else {
                    self.lower_filter_expression(document, declaration, base)?;
                }
                self.push_meta_cast_target_reference(document, declaration, *metaclass)
            }
            Expression::UnaryOp { op, operand } if is_unary_operator(op) => {
                self.lower_filter_expression(document, declaration, operand)
            }
            _ => {
                self.push_unsupported(document, UnsupportedFamily::PackageMember, node.span);
                Ok(())
            }
        }
    }

    /// Lowers a `rendering def` (BNF RenderingDefinition), mirroring `lower_view_def`: ownership,
    /// membership, an optional `:>` specialization relationship (participates in the shared
    /// `DeclarationDomain::Type` fixed point). Render-specific body members (`filter`/`render`)
    /// are out of scope -- see `DeclarationKind::RenderingDefinition`'s doc comment.
    /// Lowers a `constraint def` (BNF ConstraintDefinition), mirroring `lower_view_def`:
    /// ownership, membership, an optional `:>` specialization relationship participating in the
    /// shared `DeclarationDomain::Type` fixed point. Constraint-body expression content is out of
    /// scope for this slice and falls through to `UnsupportedFamily::ConstraintDefinitionMember`.
    pub(crate) fn lower_constraint_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ConstraintDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::ConstraintDefinition,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    individual: node.value.is_individual,
                    ..DeclarationModifiers::default()
                },
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Owning,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::OwningMembership,
            )?,
            node.value.membership.span,
        )?;
        if let Some(relationship) = &node.value.specializes {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        self.lower_constraint_def_body(document, declaration, &node.value.body)
    }

    /// Shared body walker for `constraint def`/`constraint` usage bodies (both use
    /// `ConstraintDefBody`/`ConstraintDefBodyElement` in the typed AST -- there is no separate
    /// `ConstraintUsageBody`), mirroring `lower_view_def_body`. Expression/nested-constraint
    /// content falls through to `unsupported_constraint_definition_member`.
    pub(crate) fn lower_constraint_def_body(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        body: &ConstraintDefBody,
    ) -> Result<(), ConstructionError> {
        if let ConstraintDefBody::Brace { elements, .. } = body {
            for element in elements {
                match &element.value {
                    ConstraintDefBodyElement::Dependency(node) => {
                        self.lower_dependency(document, Some(declaration), node)?;
                    }
                    ConstraintDefBodyElement::Error(error) => {
                        self.push_recovery(document, error.span);
                        self.mark_result_expressions_incomplete(declaration)?;
                    }
                    ConstraintDefBodyElement::AliasDef(node) => {
                        // New upstream member kind: kept visible as unsupported rather than dropped.
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::ConstraintDefinitionMember,
                            node.span,
                        );
                    }
                    ConstraintDefBodyElement::ReturnDecl(node) => {
                        self.lower_return_decl(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ConstraintDefinitionMember,
                            node,
                        )?;
                    }
                    ConstraintDefBodyElement::Constraint(constraint) => {
                        self.lower_constraint_usage(document, Some(declaration), constraint)?;
                    }
                    ConstraintDefBodyElement::PartUsage(part_usage) => {
                        self.lower_part_usage(document, Some(declaration), part_usage)?;
                    }
                    ConstraintDefBodyElement::InOutDecl(param) => {
                        self.lower_parameter_declaration(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ConstraintDefinitionMember,
                            param,
                        )?;
                    }
                    ConstraintDefBodyElement::MetadataKeywordUsage(_) => self.push_unsupported(
                        document,
                        UnsupportedFamily::ConstraintDefinitionMember,
                        element.span,
                    ),
                    ConstraintDefBodyElement::Annotating(member) => {
                        self.lower_annotating_member(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ConstraintDefinitionMember,
                            member,
                        )?;
                    }
                    ConstraintDefBodyElement::ReturnExpression(_) => {
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::ConstraintDefinitionMember,
                            element.span,
                        );
                        self.mark_result_expressions_incomplete(declaration)?;
                    }
                    ConstraintDefBodyElement::Expression(expression) => {
                        let element =
                            self.mint_result_expression(document, declaration, expression)?;
                        self.push_evaluation_fact(
                            element,
                            self.constraint_expression_site(document, &expression.value),
                        );
                        self.lower_constraint_expression(
                            document,
                            element,
                            UnsupportedFamily::ConstraintDefinitionMember,
                            expression,
                        )?
                    }
                    ConstraintDefBodyElement::AttributeUsage(attribute) => {
                        self.lower_attribute_usage(document, Some(declaration), attribute)?;
                    }
                    ConstraintDefBodyElement::FeatureDecl(node) => self
                        .lower_default_reference_usage(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ConstraintDefinitionMember,
                            node,
                        )?,
                    ConstraintDefBodyElement::RequireConstraint(node) => self
                        .lower_require_constraint_member(
                            document,
                            declaration,
                            UnsupportedFamily::ConstraintDefinitionMember,
                            node,
                        )?,
                    // `CalculationBodyItem = ActionBodyItem | ReturnParameterMember`: a
                    // constraint body is a `CalculationBody`, so its action-body members lower
                    // through the owner that lowers them in a calculation body.
                    ConstraintDefBodyElement::ActionMember(node) => {
                        self.lower_action_def_body_element(document, declaration, node)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Lowers a package/definition/usage-level `constraint` feature member (BNF
    /// ConstraintUsage), mirroring `lower_analysis_case_usage`: ownership, membership, a `:`
    /// typing target, and `subsets`/`redefines` subsetting relationships. Resolved upstream in
    /// `0757de13` (planning/UPSTREAM_PARSER_GAPS.md #4): `ConstraintUsage` previously had no
    /// `subsets`/`redefines` fields at all.
    pub(crate) fn lower_constraint_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserConstraintUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.name)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::ConstraintUsage,
            name,
            node.span,
            // `ast::ConstraintUsage` carries no modifier or direction field.
            DeclarationFacts {
                short_name,
                multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::FeatureMembership,
            )?,
            node.value.membership.span,
        )?;
        if let Some(relationship) = &node.value.typing {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        if let Some(relationship) = &node.value.subsets {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        if let Some(relationship) = &node.value.redefines {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::References,
            &node.value.references,
        )?;
        self.lower_constraint_def_body(document, declaration, &node.value.body)
    }

    /// Lowers `assert constraint { <boolExpr> }` / `assert constraint <name> : <ConstraintDef>
    /// { ... }` (BNF `AssertConstraintMember`, `AssertConstraintUsage`): semantically an inline,
    /// anonymous (or named) constraint usage introduced via `assert` rather than the bare
    /// `constraint` keyword. Mirrors `lower_first_stmt`'s "anonymous nested declaration" pattern
    /// (`Succession`) and reuses `lower_constraint_usage`'s typing + `lower_constraint_def_body`
    /// wiring verbatim -- `AssertConstraintMember.body` is the exact same `ConstraintDefBody`
    /// shape as `ConstraintDef`/`ConstraintUsage`, so the existing
    /// `lower_constraint_expression`/`classify_expression` evaluation machinery (Slice
    /// 1, `4ca42166`) applies unchanged.
    ///
    /// Deferred (falls through to `family`'s unsupported diagnostic):
    /// - `assert <path> { ... }` shorthand (`target` set, no `constraint` keyword): references an
    ///   existing constraint by path rather than declaring one inline; out of scope for this
    ///   slice, which targets the `constraint`-keyword forms only.
    pub(crate) fn lower_assert_constraint_member(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<AssertConstraintMember>,
    ) -> Result<(), ConstructionError> {
        // `assert <path>;` is `AssertConstraintUsage`'s `OwnedReferenceSubsetting` alternative
        // (SysML BNF `AssertConstraintUsage`, Pilot `SysML.xtext`): an anonymous usage whose
        // asserted constraint is a `::>` reference-subsetting target, the relationship
        // `validateAssertConstraintUsageReference` reads. A shorthand declares no name.
        let name = match node.value.target {
            Some(_) => super::facts::DeclaredName::Absent,
            None => self.intern_declaration_name(document, node.value.declaration_name)?,
        };
        let short_name = match node.value.target {
            Some(_) => super::facts::DeclaredName::Absent,
            None => self.intern_short_name(document, node.value.short_name)?,
        };
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::AssertConstraintUsage,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                negated: Some(node.value.is_negated),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::FeatureMembership,
            )?,
            node.value.membership.span,
        )?;
        if let Some(target) = node.value.target {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: declaration,
                kind: ReferenceKind::References,
                document,
                local: target,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        if let Some(type_name) = node.value.type_name {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(type_name)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: declaration,
                kind: ReferenceKind::FeatureTyping,
                document,
                local: type_name,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        self.lower_constraint_def_body(document, declaration, &node.value.body)
    }

    /// Lowers a requirement/objective/case-family-def-body `require`/`assume` constraint member
    /// (BNF `RequireConstraint`, `ast::RequireConstraint`): the `require constraint { ... }` /
    /// `assume constraint <name> { ... }` shape (`has_constraint_keyword == true`) declares an
    /// anonymous or named nested `ConstraintUsage` feature, structurally identical to
    /// `AssertConstraintMember`'s constraint-keyword form (`lower_assert_constraint_member`) minus
    /// the `is_negated`/shorthand-`target`/`type_name` operands `AssertConstraintMember` has and
    /// `RequireConstraint` does not. Its body *is* `ConstraintDefBody` upstream (the duplicate
    /// `RequireConstraintBody` name collapsed into the type it was always equal to), so it is
    /// dispatched through the existing `lower_constraint_def_body` walker unchanged.
    ///
    /// Deferred (falls through to `family`'s unsupported diagnostic): the `require <name>;` /
    /// `require <name> { ... }` shorthand (`has_constraint_keyword == false`), which references an
    /// *existing* constraint by name rather than declaring one. Upstream now carries that role on
    /// its own arena-backed `RequireConstraint::target`, so it can participate in the shared
    /// lexical-lookup reference machinery; wiring it is pending
    /// (planning/UPSTREAM_PARSER_GAPS.md, "Typed upstream, not yet lowered here"). Likewise
    /// `require constraint <name> : <Type>;` / `require
    /// constraint <name> :>> <target>;` (a `:`/`:>>` clause after the name) fails to parse as
    /// `RequireConstraint` at all upstream (no field for either), so those never reach this
    /// function in the first place.
    pub(crate) fn lower_require_constraint_member(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<RequireConstraint>,
    ) -> Result<(), ConstructionError> {
        let name = if node.value.has_constraint_keyword {
            self.intern_declaration_name(document, node.value.name)?
        } else {
            super::facts::DeclaredName::Absent
        };
        let required_constraint_text = match &node.value.body {
            ConstraintDefBody::Brace { elements, .. }
                if !node.value.is_assume
                    && node.value.has_constraint_keyword
                    && node.value.name.is_none() =>
            {
                let mut expressions = elements.iter().filter_map(|element| match &element.value {
                    ConstraintDefBodyElement::Expression(expression) => Some(expression.span),
                    _ => None,
                });
                match (expressions.next(), expressions.next()) {
                    (Some(span), None) => self.documents[document.index()]
                        .parsed
                        .source
                        .as_str()
                        .get(span.offset..span.offset + span.len)
                        .map(Into::into),
                    _ => None,
                }
            }
            _ => None,
        };
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            if node.value.is_assume {
                DeclarationKind::AssumeConstraintUsage
            } else {
                DeclarationKind::RequireConstraintUsage
            },
            name,
            node.span,
            // `has_constraint_keyword` selects the authored form (checked above) rather than
            // modifying the declaration; `is_assume` rides the declaration kind, because it is
            // what makes `RequirementConstraintMembership.kind` derivable.
            DeclarationFacts {
                rare: crate::lower::facts::RareDeclarationFacts {
                    required_constraint_text,
                    ..Default::default()
                }
                .into_sparse(),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        // `require constraint c : C;` -- `ConstraintUsageDeclaration` is an ordinary
        // `UsageDeclaration` (SysML BNF 2066-2071), so the declared usage may be typed.
        self.lower_feature_specializations(
            document,
            declaration,
            &node.value.specializations,
            None,
        )?;
        if let Some(value) = &node.value.value {
            self.record_feature_value(document, declaration, value)?;
        }
        if !node.value.has_constraint_keyword {
            let Some(target) = node.value.target else {
                self.push_unsupported(document, family, node.span);
                return Ok(());
            };
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: declaration,
                kind: ReferenceKind::Subsetting,
                document,
                local: target,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        self.lower_constraint_def_body(document, declaration, &node.value.body)
    }

    /// Lowers a `calc def` (BNF CalculationDefinition), mirroring `lower_action_def`: ownership,
    /// membership, an optional `:>` specialization relationship participating in the shared
    /// `DeclarationDomain::Type` fixed point. Resolved upstream in `0757de13`
    /// (planning/UPSTREAM_PARSER_GAPS.md #3): `CalcDef` previously dropped its parsed `:>` clause.
    /// Calculation-expression body content is out of scope and falls through to
    /// `UnsupportedFamily::CalcDefinitionMember`.
    pub(crate) fn lower_calc_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<CalcDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::CalcDefinition,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    individual: node.value.is_individual,
                    ..DeclarationModifiers::default()
                },
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Owning,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::OwningMembership,
            )?,
            node.value.membership.span,
        )?;
        if let Some(relationship) = &node.value.specializes {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        self.lower_calc_def_body(document, declaration, &node.value.body)
    }

    /// Retains an index or selection primary as an owned expression tree. Operator arguments
    /// already have identities; register their shapes and lower each in that identity instead
    /// of flattening indexing into the surrounding feature chain (KerML 8.3.4.8.4, .6).
    pub(super) fn lower_access_operator_argument(
        &mut self,
        document: DocumentIdx,
        expression: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        let mut site = self.calc_expression_site(document, &node.value);
        if matches!(
            node.value,
            Expression::Index { .. }
                | Expression::CollectionOp {
                    op: CollectionOperator::Select,
                    ..
                }
        ) {
            site.operand_scope = crate::lower::facts::ExpressionOperandScope::OwnedArguments;
        }
        self.push_evaluation_fact(expression, site);
        if let Expression::Index { base, operands, .. } = &node.value {
            self.note_expression_node(expression, node);
            let arguments = self.operator_arguments(expression)?;
            let nodes = std::iter::once(base.as_ref()).chain(
                operands
                    .value
                    .elements
                    .iter()
                    .map(|element| &element.expression),
            );
            if arguments.len() != operands.value.elements.len() + 1 {
                return Err(ConstructionError::InvalidIdentity);
            }
            for (argument, operand) in arguments.into_iter().zip(nodes) {
                self.record_value_expression_shape(
                    document,
                    argument.argument,
                    argument.result,
                    operand,
                )?;
                self.lower_access_operator_argument(document, argument.argument, operand)?;
            }
            Ok(())
        } else if let Expression::CollectionOp {
            op: CollectionOperator::Select,
            base,
            args,
            brace_body,
            ..
        } = &node.value
        {
            self.note_expression_node(expression, node);
            let arguments = self.operator_arguments(expression)?;
            // record_operator_expression mints this contiguous range from the same accepted
            // AST node, including its callback. Recovery cannot supply a different shape here;
            // a mismatch is an internal identity violation, not malformed user syntax.
            if arguments.len() != 1 + args.len() + usize::from(brace_body.is_some()) {
                return Err(ConstructionError::InvalidIdentity);
            }
            let nodes =
                std::iter::once(base.as_ref()).chain(args.iter().map(|argument| &argument.value));
            for (argument, operand) in arguments.iter().zip(nodes) {
                self.record_value_expression_shape(
                    document,
                    argument.argument,
                    argument.result,
                    operand,
                )?;
                self.lower_access_operator_argument(document, argument.argument, operand)?;
            }
            if let Some(body) = brace_body {
                let argument = arguments.last().ok_or(ConstructionError::InvalidIdentity)?;
                self.lower_expression_body_contents(document, argument.argument, body)?;
            }
            Ok(())
        } else {
            self.lower_calc_expression(
                document,
                expression,
                UnsupportedFamily::CalcDefinitionMember,
                node,
            )
        }
    }

    /// KerML 8.2.5.8.3: an ExpressionBody has its own parameter/member scope.
    /// Reuse the calculation member dispatcher instead of treating callback parameters
    /// as operands in the caller's scope. Evaluation of the callback stays explicit
    /// and separate from admitting and resolving its authored body.
    fn lower_expression_body(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        body: &Node<CollectionOperatorBody>,
    ) -> Result<(), ConstructionError> {
        let (expression, _) = self.push_owned_expression(
            document,
            owner,
            DeclarationKind::KermlExpression,
            None,
            body.span,
        )?;
        self.lower_expression_body_contents(document, expression, body)
    }

    fn lower_expression_body_contents(
        &mut self,
        document: DocumentIdx,
        expression: DeclarationId,
        body: &Node<CollectionOperatorBody>,
    ) -> Result<(), ConstructionError> {
        if let Some(doc) = &body.value.doc {
            self.record_doc_comment(document, expression, doc)?;
        }
        for parameter in &body.value.parameters {
            let usage = &parameter.value.declaration.value;
            let name = self.intern_declaration_name(document, usage.identification.name)?;
            let short_name = self.intern_short_name(document, usage.identification.short_name)?;
            let direction = direction_node_fact(parameter.value.direction.as_ref());
            let declaration = self.push_typed_declaration(
                document,
                Some(expression),
                DeclarationKind::ParameterUsage,
                name,
                parameter.span,
                DeclarationFacts {
                    short_name,
                    direction,
                    modifiers: DeclarationModifiers {
                        reference: parameter.value.reference_keyword_span.is_some(),
                        ordered: usage.multiplicity_modifiers.is_ordered(),
                        nonunique: !usage.multiplicity_modifiers.is_unique(),
                        ..DeclarationModifiers::default()
                    },
                    multiplicity: multiplicity_facts(usage.multiplicity.as_ref()),
                    ..DeclarationFacts::none()
                },
            )?;
            self.push_membership(
                declaration,
                MembershipKind::Feature,
                Visibility::Default,
                parameter.span,
            )?;
            self.lower_usage_declaration_clauses(document, declaration, usage, false, direction)?;
            if let CollectionOperatorParameterTerminator::Body { doc: Some(doc), .. } =
                &parameter.value.terminator
            {
                self.record_doc_comment(document, declaration, doc)?;
            }
        }
        self.lower_calc_body_elements(document, expression, &body.value.members)?;
        if let Some(result) = &body.value.result {
            let result_expression = self.mint_result_expression(document, expression, result)?;
            self.push_evaluation_fact(
                result_expression,
                self.calc_expression_site(document, &result.value),
            );
            self.lower_calc_expression(
                document,
                result_expression,
                UnsupportedFamily::CalcDefinitionMember,
                result,
            )?;
        }
        Ok(())
    }

    /// Shared body walker for `calc def`/`calc` usage bodies (both use `CalcDefBody`/
    /// `CalcDefBodyElement` in the typed AST -- there is no separate `CalcUsageBody`), mirroring
    /// `lower_constraint_def_body`. Expression bodies reuse the same member dispatcher so local
    /// declarations and return expressions are lowered in their owning scope.
    pub(crate) fn lower_calc_def_body(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        body: &CalcDefBody,
    ) -> Result<(), ConstructionError> {
        if let CalcDefBody::Brace { elements, .. } = body {
            self.lower_calc_body_elements(document, declaration, elements)?;
        }
        Ok(())
    }

    fn lower_calc_body_elements(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        elements: &[Node<CalcDefBodyElement>],
    ) -> Result<(), ConstructionError> {
        for element in elements {
            self.lower_calc_body_element(document, declaration, element)?;
        }
        Ok(())
    }

    fn lower_calc_body_element(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        element: &Node<CalcDefBodyElement>,
    ) -> Result<(), ConstructionError> {
        match &element.value {
            CalcDefBodyElement::Dependency(node) => {
                self.lower_dependency(document, Some(declaration), node)?;
            }
            CalcDefBodyElement::Error(error) => {
                self.push_recovery(document, error.span);
                self.mark_result_expressions_incomplete(declaration)?;
            }
            // KerML `flow of <payload> from <a> to <b>;` in a calc-shaped body
            // (`classifier`/`struct`/`class`/`behavior`, KerML 8.2's `Flow`). Upstream
            // types the whole declaration, so it lowers through the same
            // `lower_flow_usage` an action body uses rather than being reported as an
            // unsupported member.
            CalcDefBodyElement::FlowUsage(node) => {
                self.lower_flow_usage(document, declaration, node)?;
            }
            CalcDefBodyElement::AliasDef(node) => {
                self.lower_alias_def(document, Some(declaration), node)?;
            }
            CalcDefBodyElement::CalcUsage(calc_usage) => {
                self.lower_calc_usage(document, Some(declaration), calc_usage)?;
            }
            CalcDefBodyElement::CalcDef(calc_def) => {
                self.lower_calc_def(document, Some(declaration), calc_def)?;
            }
            CalcDefBodyElement::PartUsage(part_usage) => {
                self.lower_part_usage(document, Some(declaration), part_usage)?;
            }
            // `MemberPrefix Package`/`LibraryPackage` in a KerML type body, lowered
            // through the same owners a top-level package declaration uses.
            CalcDefBodyElement::Package(member) => {
                self.lower_package(document, Some(declaration), &member.package)?;
            }
            CalcDefBodyElement::LibraryPackage(member) => {
                self.lower_library_package(document, Some(declaration), &member.package)?;
            }
            CalcDefBodyElement::MetadataKeywordUsage(_) => self.push_unsupported(
                document,
                UnsupportedFamily::CalcDefinitionMember,
                element.span,
            ),
            // `CalculationBodyItem = ActionBodyItem | ReturnParameterMember`, so a
            // calculation body owns every action-body member as well as its own `return`.
            // They arrive through the action dispatcher rather than as restated variants,
            // and lower through the owner that already lowers them in an action body.
            CalcDefBodyElement::ActionMember(node) => {
                self.lower_action_def_body_element(document, declaration, node)?;
            }
            CalcDefBodyElement::KermlRelationship(node) => {
                self.lower_kerml_relationship_decl(document, declaration, node)?;
            }
            CalcDefBodyElement::Annotating(member) => {
                self.lower_annotating_member(
                    document,
                    Some(declaration),
                    UnsupportedFamily::CalcDefinitionMember,
                    member,
                )?;
            }
            CalcDefBodyElement::ReturnExpression(expression)
            | CalcDefBodyElement::Expression(expression) => {
                let element = self.mint_result_expression(document, declaration, expression)?;
                self.push_evaluation_fact(
                    element,
                    self.calc_expression_site(document, &expression.value),
                );
                self.lower_calc_expression(
                    document,
                    element,
                    UnsupportedFamily::CalcDefinitionMember,
                    expression,
                )?
            }
            CalcDefBodyElement::ReturnDecl(return_decl) => {
                self.lower_return_decl(
                    document,
                    Some(declaration),
                    UnsupportedFamily::CalcDefinitionMember,
                    return_decl,
                )?;
            }
            CalcDefBodyElement::AttributeUsage(nested) => {
                self.lower_attribute_usage(document, Some(declaration), nested)?;
            }
            CalcDefBodyElement::KermlClassifier(nested) => {
                self.lower_kerml_classifier_decl(document, Some(declaration), nested)?;
            }
            CalcDefBodyElement::KermlFeature(nested) => {
                self.lower_kerml_feature_member(
                    document,
                    Some(declaration),
                    UnsupportedFamily::CalcDefinitionMember,
                    nested,
                )?;
            }
            CalcDefBodyElement::DefaultReferenceUsage(node) => {
                self.lower_default_reference_usage(
                    document,
                    Some(declaration),
                    UnsupportedFamily::CalcDefinitionMember,
                    node,
                )?;
            }
            CalcDefBodyElement::Invariant(node) => {
                self.lower_kerml_invariant_member(document, Some(declaration), node)?;
            }
            CalcDefBodyElement::Connector(node) => {
                self.lower_kerml_connector_member(
                    document,
                    declaration,
                    UnsupportedFamily::CalcDefinitionMember,
                    node,
                )?;
            }
            CalcDefBodyElement::Binding(node) => {
                self.lower_kerml_binding_member(document, declaration, node)?;
            }
            CalcDefBodyElement::Succession(node) => {
                self.lower_kerml_succession_member(document, declaration, node)?;
            }
            CalcDefBodyElement::Import(node) => {
                self.lower_import(document, Some(declaration), node)?;
            }
            CalcDefBodyElement::AssertConstraint(node) => {
                self.lower_assert_constraint_member(document, declaration, node)?;
            }
        }
        Ok(())
    }

    /// Lowers a package/definition/usage-level `calc` feature member (BNF CalculationUsage),
    /// mirroring `lower_analysis_case_usage`: ownership, membership, the shared
    /// `OccurrenceUsagePrefix`, every `Typings` target, and `redefines` targets.
    /// `CalcUsage::redefines` is a bare `Vec<QualifiedReferenceId>` rather than a
    /// `Node<SubsettingRelationship>`, so each target is pushed as its own `Redefinition`
    /// reference using that target's own resolved span (via `qualified_reference`) rather than
    /// through `lower_subsetting_relationship`. Body content shares
    /// `UnsupportedFamily::CalcDefinitionMember` with the `def` form.
    pub(crate) fn lower_calc_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserCalcUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::CalcUsage,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    ordered: node.value.multiplicity_modifiers.is_ordered(),
                    nonunique: !node.value.multiplicity_modifiers.is_unique(),
                    ..occurrence_prefix_modifiers(&node.value.prefix)
                },
                direction: occurrence_prefix_direction(&node.value.prefix),
                portion_kind: portion_kind_node_fact(node.value.prefix.portion()),
                multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            self.member_visibility(
                &node.value.membership,
                ParserMembershipKind::FeatureMembership,
            )?,
            node.value.membership.span,
        )?;
        self.lower_occurrence_prefix_members(document, declaration, &node.value.prefix)?;
        // Constructs the canonical value Expression/result and preserves its authored spelling.
        // This usage family does not yet classify the expression operands.
        if let Some(feature_value) = &node.value.value {
            self.record_feature_value(document, declaration, feature_value)?;
        }
        if let Some(relationship) = &node.value.typing {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        if let Some(targets) = &node.value.redefines {
            for target in targets.iter().copied() {
                let span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(target)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                self.push_reference(PendingReference {
                    source: declaration,
                    kind: ReferenceKind::Redefinition,
                    document,
                    local: target,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?;
            }
        }
        if let Some(relationship) = &node.value.subsets {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::References,
            &node.value.references,
        )?;
        self.lower_calc_def_body(document, declaration, &node.value.body)
    }
}

/// The names a unit expression is written with, left to right. An exponent is a literal and names
/// nothing.
fn unit_reference_names(
    expression: &Expression,
    names: &mut Vec<sysml_v2_parser::ast::QualifiedReferenceId>,
) {
    match expression {
        Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => names.push(*target),
        Expression::BinaryOp { left, right, .. } => {
            unit_reference_names(&left.value, names);
            unit_reference_names(&right.value, names);
        }
        Expression::Sequence { operands, .. } => {
            for element in &operands.value.elements {
                unit_reference_names(&element.expression.value, names);
            }
        }
        _ => {}
    }
}

/// The element a bare (possibly qualified or dotted) name operand references, if the operand is
/// one.
fn bare_reference(node: &Node<Expression>) -> Option<sysml_v2_parser::ast::QualifiedReferenceId> {
    match &node.value {
        Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => Some(*target),
        _ => None,
    }
}

/// The function a `->f g` arrow invocation passes without parentheses (KerML
/// `FunctionReferenceExpression`): the parser records it as the single positional argument of a
/// body-less collection operation whose node ends where that argument ends, which a
/// parenthesized `->f(g)` argument list never does.
fn function_reference_argument(
    node: &Node<Expression>,
) -> Option<sysml_v2_parser::ast::QualifiedReferenceId> {
    let Expression::CollectionOp {
        args, brace_body, ..
    } = &node.value
    else {
        return None;
    };
    let [argument] = args.as_slice() else {
        return None;
    };
    if brace_body.is_some()
        || argument.parameter.is_some()
        || argument.value.span.offset + argument.value.span.len != node.span.offset + node.span.len
    {
        return None;
    }
    bare_reference(&argument.value)
}
