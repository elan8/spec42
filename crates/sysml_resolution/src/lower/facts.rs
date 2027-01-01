//! Phase 2: the authored-fact records lowering produces.

use std::sync::Arc;

use source_identity::ContentDigest;
use source_identity::SourceLanguage;
use source_identity::SourceRole;
use sysml_v2_parser::{
    ast::{
        BasicFeaturePrefix, BasicUsagePrefix, DefinitionPrefix, Expression, FeaturePrefix,
        FeaturePrefixHead, FeatureVariability, InOut, KermlClassifierKeyword, KermlFeatureKind,
        Multiplicity, Node, OccurrencePortionKind as ParserOccurrencePortionKind,
        OccurrenceUsagePrefix, QualifiedReferenceId, Span,
    },
    ParseError, ParsedDocument,
};

use crate::model::{
    AuthoredReferenceId, DeclarationId, DeclarationKind, DocumentIdx, MembershipKind, NameId,
    ReferenceKind, SymbolPathId, Visibility,
};
use crate::MembershipRole;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthoredImportShape {
    Membership,
    Namespace,
    Filter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AuthoredImportFacts {
    pub(crate) shape: AuthoredImportShape,
    pub(crate) recursive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct RelationshipFlags {
    /// The authored target is a dotted feature chain (`a.b`, KerML `FeatureChain`), so it is
    /// resolved segment by segment through each hop's type rather than as a `::` qualified
    /// name. Set by `push_reference` from the parser's typed separators; never inferred from text.
    pub(crate) dotted: bool,
    pub(crate) conjugated: bool,
    pub(crate) implied: bool,
    pub(crate) recursive: bool,
    pub(crate) wildcard: bool,
    /// `import all`: the import considers every membership, whatever its visibility (KerML
    /// 8.3.2.4 `isImportAll`).
    pub(crate) import_all: bool,
    /// The authored target uses the bracketed filtered-import shape. View exposes retain this
    /// separately from namespace wildcards so the exposed-element query can report the shape as
    /// unsupported instead of treating its resolved namespace as an explicitly exposed element.
    pub(crate) filtered: bool,
    pub(crate) direction: Option<ParameterDirection>,
    /// Mirrors the `variation` keyword prefix (BNF `BasicDefinitionPrefix`, `DefinitionPrefix::
    /// Variation`) on the owning `part`/`part def` declaration whose `FeatureTyping`/
    /// `Subclassification` reference carries this flag -- the same convention `conjugated` uses
    /// for a port's typing target polarity, rather than inventing a new relationship kind. Set on
    /// `lower_part_usage`'s own typing reference (e.g. `variation part transmission :
    /// Transmission;`); the sibling `abstract` prefix is deliberately left unrepresented, as
    /// before this slice.
    pub(crate) variation: bool,
    /// What the authored position of an `ExpressionOperand` reference makes of its target; `None`
    /// on every other reference kind. Set by lowering from the parser's expression shape, so a
    /// consumer never re-derives it from the target or the source text.
    pub(crate) operand_role: Option<ExpressionOperandRole>,
}

/// The KerML expression element an `ExpressionOperand` reference is the member reference of.
///
/// Every role is resolved and numbered alike (evaluation pairs operand slots by ordinal), but
/// only a [`ExpressionOperandRole::FeatureReference`] is a `FeatureReferenceExpression` whose
/// referent must be a Feature (KerML 8.3.4.8.5 `validateFeatureReferenceExpressionReferentIsFeature`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExpressionOperandRole {
    /// A `FeatureReferenceExpression` (KerML `FeatureReferenceMember`).
    FeatureReference,
    /// The operand of `meta`, which KerML reads as an implicit `MetadataAccessExpression`'s
    /// `ElementReferenceMember` and which may name any Element. (An authored `X.metadata` is its
    /// own element instead, see `ReferenceKind::MetadataAccessTarget`.)
    MetadataReference,
    /// The function a `->f g` arrow invocation passes without parentheses (KerML
    /// `FunctionReferenceExpression`, whose member is an Expression typed by the named function).
    FunctionReference,
    /// The `FeatureChainMember` a `.?`/`.` selection names.
    FeatureChainMember,
    /// The bare type of an `accept T` payload shorthand (SysML `PayloadFeature`'s
    /// `OwnedFeatureTyping`), not a feature reference.
    PayloadTyping,
}

/// The `in`/`out`/`inout` direction prefix on a directed parameter declaration (BNF `InOutDecl`),
/// carried as a fact on the declaration's `FeatureTyping` reference (see
/// `DeclarationKind::ParameterUsage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParameterDirection {
    In,
    Out,
    InOut,
}

/// One authored multiplicity bound (`[lower..upper]`).
///
/// The parser stores each bound as a full `Expression` (`ast::Multiplicity`), and a bound written
/// as `*` -- or omitted entirely, as in `[1..*]`'s upper and both of `[*]`'s -- is `None` on that
/// side. A missing bound in an authored multiplicity is therefore the unbounded bound, which is
/// why absence and `Unbounded` are the same fact here; a declaration with no `[...]` at all
/// carries no `MultiplicityRecord` in the first place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MultiplicityBound {
    /// No bound authored on this side: unbounded.
    Unbounded,
    /// A bound that folds to a literal integer from literals alone (`[3]`, `[0..4]`).
    Literal(i64),
    /// A bound written from literals alone whose value is not an integer (`[1.5]`, `["a"]`,
    /// `[true]`, `[null]`). It is model-level evaluable, and what it evaluates to is not a
    /// natural number (KerML 8.3.4.11.2 `validateMultiplicityRangeBoundResultTypes`).
    NonIntegerLiteral,
    /// A bound authored as a non-literal expression (`[1..n]`, `[a#(0)]`). Published as an explicit
    /// non-literal fact -- its effective value needs operand resolution, which this fact family
    /// deliberately does not perform, and it is never recovered by re-reading authored text.
    Expression,
}

/// The authored end multiplicities of one Succession, indexed by connector-end position: the
/// source (`first`, `connectorEnd->at(1)`) and the target (`then`, `connectorEnd->at(2)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SuccessionEndMultiplicities {
    pub(crate) source: Option<MultiplicityRecord>,
    pub(crate) target: Option<MultiplicityRecord>,
}

impl SuccessionEndMultiplicities {
    /// The fact for a succession's authored end multiplicities, or `None` when neither end has one.
    pub(crate) fn authored(
        source: Option<MultiplicityRecord>,
        target: Option<MultiplicityRecord>,
    ) -> Option<Box<Self>> {
        (source.is_some() || target.is_some()).then(|| Box::new(Self { source, target }))
    }
}

/// The authored multiplicity of one declaration (BNF `MultiplicityBounds`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MultiplicityRecord {
    pub(crate) lower: MultiplicityBound,
    pub(crate) upper: MultiplicityBound,
    pub(crate) span: Span,
    /// The authored bound expressions, in source order, which the owned `MultiplicityRange`'s
    /// `bound` Expressions are minted at. It is the provenance of `lower`: a single-bound `[n]`
    /// authors no `lowerBound` (`bound_spans.lower` is `None`), and `lower` is then the effective
    /// lower bound, equal to the upper bound (KerML 8.3.4.11, `MultiplicityRange::lowerBound`).
    /// Boxed to keep the record small where it is stored inline, in
    /// [`SuccessionEndMultiplicities`].
    pub(crate) bound_spans: Box<MultiplicityBoundSpans>,
}

/// The authored bound expressions of a multiplicity (`lowerBound`, `upperBound`): the source span
/// each `bound` Expression is minted at, and its Expression metaclass.
///
/// `lower` is `None` for the single-bound form; `upper` is always authored (an unbounded `*` is a
/// `LiteralInfinity` bound).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MultiplicityBoundSpans {
    pub(crate) lower: Option<MultiplicityBoundSite>,
    pub(crate) upper: MultiplicityBoundSite,
}

/// One authored bound expression of a multiplicity: where its `bound` Expression is minted, its
/// metaclass, the form its result type is derived from, and the feature-reference operands
/// lowering resolves for it (in source order). An `Unsupported` form lists none: that bound is
/// lowered as a general expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MultiplicityBoundSite {
    pub(crate) span: Span,
    pub(crate) kind: DeclarationKind,
    pub(crate) form: MultiplicityBoundForm,
    pub(crate) operands: Box<[sysml_v2_parser::ast::QualifiedReferenceId]>,
}

/// How the result type of a multiplicity `bound` Expression is derived (KerML 8.3.4.11.2
/// `validateMultiplicityRangeBoundResultTypes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MultiplicityBoundForm {
    /// Literal-only: decided by the owner's `MultiplicityBound` fact.
    Literal,
    /// A lone `FeatureReferenceExpression`: its result is typed by the referent's types.
    FeatureReference,
    /// Signs and `+`, `-`, `*` over integer literals and feature references: an
    /// `IntegerFunctions` invocation whose result is an Integer when every operand is one.
    IntegerArithmetic,
    /// Any other shape: no result type is derived, and the rule stays unanswered.
    Unsupported,
}

/// The result-type form of a bound expression, collecting its feature-reference operands.
pub(crate) fn multiplicity_bound_form(
    expression: &Expression,
    operands: &mut Vec<sysml_v2_parser::ast::QualifiedReferenceId>,
) -> MultiplicityBoundForm {
    use sysml_v2_parser::ast::{BinaryOperator, UnaryOperator};
    if matches!(expression, Expression::LiteralInfinity)
        || literal_bound_value(expression).is_some()
    {
        return MultiplicityBoundForm::Literal;
    }
    match expression {
        Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => {
            operands.push(*target);
            MultiplicityBoundForm::FeatureReference
        }
        Expression::Sequence { operands: list, .. } => match list.value.elements.as_slice() {
            [only] => multiplicity_bound_form(&only.expression.value, operands),
            _ => MultiplicityBoundForm::Unsupported,
        },
        Expression::UnaryOp {
            op: UnaryOperator::Plus | UnaryOperator::Minus,
            operand,
        } => integer_operand(&operand.value, operands),
        Expression::BinaryOp {
            op: BinaryOperator::Add | BinaryOperator::Sub | BinaryOperator::Mul,
            left,
            right,
        } => match (
            integer_operand(&left.value, operands),
            integer_operand(&right.value, operands),
        ) {
            (
                MultiplicityBoundForm::IntegerArithmetic,
                MultiplicityBoundForm::IntegerArithmetic,
            ) => MultiplicityBoundForm::IntegerArithmetic,
            _ => MultiplicityBoundForm::Unsupported,
        },
        _ => MultiplicityBoundForm::Unsupported,
    }
}

/// An operand of integer arithmetic: an integer literal, a feature reference, or nested integer
/// arithmetic. Anything else makes the whole bound `Unsupported`.
fn integer_operand(
    expression: &Expression,
    operands: &mut Vec<sysml_v2_parser::ast::QualifiedReferenceId>,
) -> MultiplicityBoundForm {
    match literal_bound_value(expression) {
        Some(LiteralBoundValue::Integer(_)) => return MultiplicityBoundForm::IntegerArithmetic,
        Some(LiteralBoundValue::NonInteger) => return MultiplicityBoundForm::Unsupported,
        None => {}
    }
    match multiplicity_bound_form(expression, operands) {
        MultiplicityBoundForm::FeatureReference | MultiplicityBoundForm::IntegerArithmetic => {
            MultiplicityBoundForm::IntegerArithmetic
        }
        _ => MultiplicityBoundForm::Unsupported,
    }
}

/// The KerML metaclass of an expression node that is an Expression element in its own right
/// without owning any further structure: a literal (`LiteralBoolean`, `LiteralInteger`,
/// `LiteralRational`, `LiteralString`), a `NullExpression` (`null` or `()`), or a
/// `MetadataAccessExpression` (`X.metadata`). `None` for every other node.
pub(crate) fn leaf_expression_kind(expression: &Expression) -> Option<DeclarationKind> {
    Some(match expression {
        Expression::LiteralBoolean(_) => DeclarationKind::KermlLiteralBoolean,
        Expression::LiteralInteger(_) => DeclarationKind::KermlLiteralInteger,
        Expression::LiteralReal(_) => DeclarationKind::KermlLiteralRational,
        Expression::LiteralString(_) => DeclarationKind::KermlLiteralString,
        Expression::Null => DeclarationKind::KermlNullExpression,
        Expression::MetadataAccess(_) => DeclarationKind::KermlMetadataAccessExpression,
        Expression::LiteralInfinity => DeclarationKind::KermlLiteralInfinity,
        _ => return None,
    })
}

/// The `snapshot`/`timeslice` portion prefix on an occurrence usage (`ast::OccurrencePortionKind`).
///
/// Note the bare `portion` keyword is a separate, unrelated modifier. In KerML scope it is
/// reachable as `ast::KermlFeatureMember::is_portion` and lowers to `DeclarationModifiers::portion`;
/// only the two portion *kinds* below are reachable here, and only on `OccurrenceUsage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortionKind {
    Snapshot,
    Timeslice,
}

/// The normative role of a feature owned through a `TransitionFeatureMembership`.
///
/// This comes from the typed transition grammar and is never reconstructed from child order,
/// declaration kind, a name, or rendered output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransitionFeatureRole {
    Trigger,
    Guard,
    Effect,
}

/// The closed set of declaration modifier prefixes the pinned parser can express.
///
/// Deliberately not a `Vec<String>` of labels: each flag is a typed fact with exactly one parser
/// field behind it. Modifiers the parser cannot represent at all -- SysML `readonly`, SysML
/// `variable`, `unique`, and the bare `portion` prefix -- are absent from this set by construction
/// rather than defaulted to `false`; see `planning/UPSTREAM_PARSER_GAPS.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct DeclarationModifiers {
    /// `abstract` (`ast::DefinitionPrefix::Abstract`, or a bare `is_abstract` field).
    pub(crate) is_abstract: bool,
    /// `variation` (`ast::DefinitionPrefix::Variation`, or a bare `is_variation` field).
    pub(crate) variation: bool,
    /// `individual`.
    pub(crate) individual: bool,
    /// `derived`.
    pub(crate) derived: bool,
    /// `end` used as a feature prefix (distinct from the `end name : T;` declaration form, which
    /// is its own `DeclarationKind`).
    pub(crate) end: bool,
    /// `ref` used as a feature prefix (distinct from the `ref name : T;` declaration form).
    pub(crate) reference: bool,
    /// `constant`.
    pub(crate) constant: bool,
    /// `event`.
    pub(crate) event: bool,
    /// `standard`, on a library package.
    pub(crate) standard: bool,
    /// `all`, the sufficiency prefix.
    pub(crate) all: bool,
    /// KerML `composite`.
    pub(crate) composite: bool,
    /// KerML `portion` (reachable only through `KermlFeatureMember`).
    pub(crate) portion: bool,
    /// KerML `var`.
    pub(crate) var: bool,
    /// KerML `member`.
    pub(crate) member: bool,
    /// `parallel`, the state body modifier (`StateDefBody`/`StateUsageBody`, SysML BNF 1192:
    /// `( isParallel ?= 'parallel' )?`), which is `StateDefinition::isParallel` /
    /// `StateUsage::isParallel`.
    pub(crate) parallel: bool,
    /// `ordered`, the collection modifier.
    pub(crate) ordered: bool,
    /// `nonunique`, the collection modifier.
    pub(crate) nonunique: bool,
}

impl DeclarationModifiers {
    /// Whether `isVariation` holds only because it is implied, not authored.
    ///
    /// An `EnumerationDefinition` is always a variation (`validateEnumerationDefinitionIsVariation`;
    /// the Pilot's `EnumerationDefinitionImpl.isVariation` is constantly true), and its grammar has
    /// no `variation` keyword slot.
    pub(crate) fn implied_variation(&self, kind: crate::model::DeclarationKind) -> bool {
        kind == crate::model::DeclarationKind::EnumerationDefinition && !self.variation
    }

    /// The effective `isVariation`: authored `variation` or implied by the metaclass.
    pub(crate) fn effectively_variation(&self, kind: crate::model::DeclarationKind) -> bool {
        self.variation || self.implied_variation(kind)
    }

    /// Whether `isAbstract` holds only because it is implied, not authored.
    ///
    /// SysML requires a variation Definition or Usage to be abstract
    /// (`validateDefinitionVariationIsAbstract`, `validateUsageVariationIsAbstract`), and the
    /// grammar makes `abstract` and `variation` mutually exclusive alternatives of one prefix
    /// slot. The Pilot's `DefinitionAdapter`/`UsageAdapter.postProcess` therefore set
    /// `isAbstract` for every variation. The authored `is_abstract` fact is kept unchanged so the
    /// implied value stays distinguishable from a written `abstract`.
    pub(crate) fn implied_abstract(&self, kind: crate::model::DeclarationKind) -> bool {
        self.effectively_variation(kind) && !self.is_abstract
    }

    /// The effective `Type::isAbstract`: authored `abstract` or implied by a variation.
    pub(crate) fn effectively_abstract(&self, kind: crate::model::DeclarationKind) -> bool {
        self.is_abstract || self.implied_abstract(kind)
    }
}

/// The authored presentation-adjacent facts of one declaration, recorded at the point its typed
/// parser node is lowered.
///
/// Held in a dense side table parallel to `SemanticModelStorage::declarations` rather than widened
/// into `Declaration`, which stays the compact identity/ownership record every resolution index is
/// built over.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct DeclarationFacts {
    /// The `<shortName>` identification prefix, where the owning parser node has the field.
    pub(crate) short_name: DeclaredName,
    /// The effective name a never-authored element derives from its context, which it does not
    /// declare: a `ConjugatedPortDefinition`'s `~` + its original definition's name (SysML
    /// `ConjugatedPortDefinition::effectiveName`). `None` for every authored declaration.
    pub(crate) derived_name: Option<NameId>,
    pub(crate) modifiers: DeclarationModifiers,
    pub(crate) portion_kind: Option<PortionKind>,
    pub(crate) direction: Option<ParameterDirection>,
    /// The Feature's own multiplicity (`[m]` after its declared name or typing).
    pub(crate) multiplicity: Option<Box<MultiplicityRecord>>,
    /// The cross multiplicity a connector end authors (KerML/SysML `ConnectorEnd`:
    /// `OwnedCrossMultiplicityMember? (declaredName 'references')? OwnedReferenceSubsetting`),
    /// e.g. the `[0..*]` of `from [0..*] x references y`. It constrains the end's cross feature
    /// (how many values the end has for fixed values of the other ends), not the end Feature, whose
    /// own multiplicity is never authored in this production, so it is kept apart from
    /// `multiplicity`.
    pub(crate) cross_multiplicity: Option<Box<MultiplicityRecord>>,
    /// Authored negation for a declaration whose exact metaclass owns an `isNegated` fact.
    ///
    /// Satisfy, assert, and invariant spell the polarity at different grammar positions, but
    /// generated library-specialization predicates consume this one canonical semantic fact.
    pub(crate) negated: Option<bool>,
    /// Whether this `AcceptActionUsage` is the typed trigger action of a transition. The parser
    /// records the trigger shape on `TransitionAccept`; lowering publishes it on the synthesized
    /// accept action so generated rules never infer it from an owner name or reference spelling.
    pub(crate) is_trigger_action: Option<bool>,
    /// Kind of this authored TriggerInvocationExpression; shared by checks and publication.
    pub(crate) trigger_kind: Option<sysml_contract::TriggerKind>,
    /// Whether an `AcceptActionUsage`'s first input parameter owns an authored value expression.
    /// Typed payload declarations still synthesize the required payload parameter, but have no
    /// argument expression; shorthand/time triggers do.
    pub(crate) accept_has_payload_argument: Option<bool>,
    /// Whether an `AcceptActionUsage` has the optional receiver input parameter/argument authored
    /// by a trailing `via` clause.
    pub(crate) accept_has_receiver_argument: Option<bool>,
    /// Whether a `SendActionUsage` owns its optional sender argument (`via`).
    pub(crate) send_has_sender_argument: Option<bool>,
    /// Whether a `SendActionUsage` owns its optional receiver argument (`to`).
    pub(crate) send_has_receiver_argument: Option<bool>,
    /// Whether this `IfActionUsage` has its typed `elseAction` branch. The parser records this as
    /// `IfStmt::else_body`; lowering publishes the presence bit so generated specialization rules
    /// select their anchor without reconstructing control-flow syntax.
    pub(crate) has_else_action: Option<bool>,
    /// This ParameterUsage is the TransitionUsage's first input parameter, the grammar's
    /// `EmptyParameterMember` that `checkTransitionUsageSourceBindingConnector` binds to `source`.
    pub(crate) is_transition_source_parameter: bool,
    /// This ReferenceUsage is the TransitionUsage's `transitionLink` feature, which
    /// `checkTransitionUsageSuccessionBindingConnector` binds to the transition's succession.
    pub(crate) is_transition_link: bool,
    /// This ParameterUsage is the TransitionUsage's synthesized second input parameter.
    pub(crate) is_transition_payload_parameter: bool,
    /// This ParameterUsage is the payload parameter of a transition's trigger AcceptActionUsage.
    pub(crate) is_trigger_payload_parameter: bool,
    /// This Succession is the one owned member synthesized by a TransitionUsage's `then` clause.
    pub(crate) is_transition_succession: bool,
    /// This UseCaseUsage is declared inline by `include use case`, so it is an
    /// IncludeUseCaseUsage that includes itself.
    pub(crate) is_included_use_case: bool,
    /// This annotating element is the owned annotating element of an Annotation owned by a
    /// relationship body (KerML `RelationshipBody`, `ownedRelationship += OwnedAnnotation`),
    /// not an owned member of a namespace.
    pub(crate) is_owned_annotation: bool,
    /// The authored multiplicities of a Succession's two connector ends (`first [m] a then [n]
    /// b`), present only on a `DeclarationKind::Succession` that authors at least one of them.
    ///
    /// A succession's ends are lowered as `Succession` references rather than as end-feature
    /// declarations, so their multiplicities have no declaration of their own to live on; this is
    /// their single owning fact. An absent end is "not authored", never a defaulted `1..1`.
    pub(crate) succession_end_multiplicities: Option<Box<SuccessionEndMultiplicities>>,
    /// The exact `TransitionFeatureMembership::kind` through which this child is owned.
    pub(crate) transition_feature_role: Option<TransitionFeatureRole>,
    /// The number of directly owned end Features when the owning construct's complete authored
    /// end collection is known during lowering.
    ///
    /// For a connection body this includes every supported authored end form: a positional
    /// `EndDecl` and a Feature carrying the `end` modifier. For an anonymous `FlowUsage`, KerML's
    /// `ownedEndFeatures` collection is represented by its two typed `from`/`to` endpoints. It is
    /// intentionally absent when recovery makes the authored collection incomplete, so generated
    /// specialization predicates cannot turn a partial lowering into a positive result.
    pub(crate) owned_end_feature_count: Option<u32>,
    /// Whether the result expressions this declaration owns (each an Expression under a
    /// ResultExpressionMembership) may be short of the authored ResultExpressionMemberships: body
    /// recovery hid a member, or the body is a case-family body whose expression members the
    /// parser cannot yet tell from shredded `include` members (so none of them is lowered as a
    /// result expression). Only a declaration without this flag has an exactly known set.
    pub(crate) result_expressions_incomplete: bool,
    /// This declaration's position among its owner's authored connector ends (BNF `EndDecl`).
    ///
    /// Present only on a declaration lowered from an `end` member of a connection/interface/
    /// occurrence definition body or a named inline KerML/SysML connector end, and it is what makes
    /// a connector end *positional*: KerML orders a connector's ends, and the source/target
    /// distinction of a binary connection-like definition is that order and nothing else. An end's
    /// declared label is optional and carries no ordering, so recovering the position from a name
    /// would be a guess.
    ///
    /// Absent on every other declaration, including a feature carrying the `end` modifier prefix:
    /// that prefix says a feature *is* an end, while this fact says which end of its owner it is.
    /// The two are distinct and both are needed.
    pub(crate) positional_end: Option<u32>,
    /// One-based position among the owner's authored FeatureMemberships.
    pub(crate) owned_feature_position: Option<u32>,
    /// The canonical result Feature owned by this Expression.
    pub(crate) expression_result: Option<DeclarationId>,
    /// On a `MultiplicityRange` `bound` Expression: the form its result type is derived from.
    /// Its operands are the `ExpressionOperand` references it is the source of.
    pub(crate) multiplicity_bound_form: Option<MultiplicityBoundForm>,
    /// This declaration is the implicit Multiplicity required by individual syntax.
    pub(crate) is_individual_multiplicity: bool,
    /// On a `first <node>;` written without a `then`: the declaration marks `<node>` as an
    /// initial node of its body (BNF `InitialNodeMember`) and is no succession between two.
    pub(crate) is_initial_node_marker: bool,
    /// On the continuation or the node a `then` declares: where its succession starts.
    pub(crate) then_source: Option<ThenSource>,
    /// On the expression a conditional succession owns as its guard. `GuardedSuccession` is a
    /// `TransitionUsage`, so this is the same `GuardExpressionMember` a transition owns.
    pub(crate) is_succession_guard: bool,
    /// Facts only a few declaration forms author, kept out of line; `None` when all are absent.
    pub(crate) rare: Option<Box<RareDeclarationFacts>>,
}

/// The sparse part of [`DeclarationFacts`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct RareDeclarationFacts {
    /// The owned reference subsetting of a short `render target` member. `None` means an inline
    /// `render rendering` declaration for members with the ViewRendering role.
    pub(crate) view_rendering_reference: Option<AuthoredReferenceId>,
    /// Authored trigger argument for diagram labels; captured from its expression span.
    pub(crate) trigger_argument_text: Option<Box<str>>,
    /// One-based `ActionUsage::inputParameter(i)` position when this declaration is the single
    /// action selected by a control-action branch/body syntax production.
    pub(crate) action_input_parameter_position: Option<u32>,
    /// This Feature is the argument at `position` of an instantiation expression (KerML
    /// `InvocationExpression` input parameter, or `ConstructorExpression` result feature), minted
    /// for each argument the author wrote. A named argument owns the authored Redefinition of
    /// the parameter it names.
    pub(crate) instantiation_argument: Option<InstantiationArgument>,
    /// The number of PayloadFeatures a Flow owns: one per authored `of ...` payload clause,
    /// present on every `DeclarationKind::Flow` and absent elsewhere. Payload features are not
    /// minted as declarations, so this is the single owning fact for KerML
    /// `ownedFeature->selectByKind(PayloadFeature)`; a payload's type is its `FlowPayloadType`
    /// reference, which an untyped payload does not have, so the reference count is not it.
    pub(crate) payload_feature_count: Option<u32>,
    /// The two independently named endpoints of KerML `Feature::crossFeature` and
    /// `Feature::ownedCrossFeature()` when lowering an authored owned-cross feature.
    ///
    /// The Pilot's `addCrossingSpecialization` creates the implied CrossSubsetting whose second
    /// chained feature is the owned cross feature. Publishing both identities here preserves that
    /// transformation result without asking a validation consumer to reconstruct parser syntax.
    pub(crate) cross_feature_projection: Option<CrossFeatureProjection>,
    /// SysML 7.18.3 shorthand transition source: the preceding state or entry action.
    /// Consumed by transition checks, implied source/succession relationships and role specializations.
    pub(crate) implicit_transition_source: Option<DeclarationId>,
    /// On a conditional succession: when it is taken.
    pub(crate) succession_guard: Option<SuccessionGuard>,
    /// Authored result expression text for an anonymous required constraint's notation.
    pub(crate) required_constraint_text: Option<Box<str>>,
    /// What an accept, send or assignment action does, as written after its declaration:
    /// `accept Press`, `assign level := 0`. White space is collapsed.
    pub(crate) action_text: Option<Box<str>>,
}

/// When a conditional succession is taken (SysML 7.17.5): `first a if g then b;`, and in the
/// `then` shorthand `if g then b;` and `else b;`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SuccessionGuard {
    /// The guard expression as it is written, with its white space collapsed.
    Condition(Box<str>),
    /// `else`: taken when the guards of the conditional successions before it are all false.
    Else,
}

/// The source of the succession a `then` shorthand declares (SysML 7.17.4): the nearest
/// occurrence usage lexically previous to the `then` in its body, skipping successions and
/// non-occurrence usages, so that several `then`s after one node all start at that node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThenSource {
    /// An occurrence usage declared earlier in the same body, or the control node whose own
    /// body holds the `then`.
    Declaration(DeclarationId),
    /// The node a `first <node>;` marker names. The marker's `Succession` reference resolves
    /// it.
    InitialNode(DeclarationId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CrossFeatureProjection {
    pub(crate) cross_feature: DeclarationId,
    pub(crate) owned_cross_feature: DeclarationId,
}

/// One member of a Type's ordered KerML `ownedEndFeature` collection (KerML 8.3.3.1.10), which
/// is also the owned part of `Connector::connectorEnd` and `Association::associationEnd`.
///
/// KerML gives every connector end an end Feature. The lowering represents an end in one of two
/// shapes, and the collection keeps the shape as provenance rather than flattening it:
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OwnedEndFeature {
    /// An owned end Feature that is its own declaration: an `end`-prefixed feature, a positional
    /// `EndDecl`, or a named (`references`) connector end.
    Declared(DeclarationId),
    /// A bare connector end (`connector c from a to b`, `binding a = b`): its implicit end
    /// Feature is not minted as a declaration, so the end is represented by the authored
    /// ReferenceSubsetting reference its owner carries for it.
    Bare(AuthoredReferenceId),
    /// A flow's `from`/`to` endpoint: the minted `FlowEnd` declaration together with the flow's
    /// authored FlowSource/FlowTarget `reference`, which remains the single authored endpoint
    /// fact (the end's relatedFeature derives from it).
    Flow {
        end: DeclarationId,
        reference: AuthoredReferenceId,
    },
}

/// An [`OwnedEndFeature`] together with the Type owning it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OwnedEndRecord {
    pub(crate) owner: DeclarationId,
    pub(crate) end: OwnedEndFeature,
}

impl DeclarationFacts {
    /// Facts for a declaration with no authored modifier, multiplicity, direction, or short name.
    ///
    /// Used both by synthesized anonymous scopes -- `BareConnect`, `Transition`, the state action
    /// bindings and other declarations the lowering mints to give nested references a lexical
    /// scope, which have no authored declaration syntax at all -- and by authored declaration
    /// forms whose parser node carries none of these fields.
    pub(crate) fn none() -> Self {
        Self::default()
    }

    pub(crate) fn rare(&self) -> &RareDeclarationFacts {
        static NONE: RareDeclarationFacts = RareDeclarationFacts::NONE;
        self.rare.as_deref().unwrap_or(&NONE)
    }

    pub(crate) fn rare_mut(&mut self) -> &mut RareDeclarationFacts {
        self.rare.get_or_insert_with(Box::default)
    }
}

impl RareDeclarationFacts {
    const NONE: Self = Self {
        view_rendering_reference: None,
        trigger_argument_text: None,
        action_input_parameter_position: None,
        instantiation_argument: None,
        payload_feature_count: None,
        cross_feature_projection: None,
        implicit_transition_source: None,
        succession_guard: None,
        required_constraint_text: None,
        action_text: None,
    };

    /// The out-of-line form of these facts: `None` when every fact is absent.
    pub(crate) fn into_sparse(self) -> Option<Box<Self>> {
        (self != Self::NONE).then(|| Box::new(self))
    }
}

/// Which annotation production a `DocumentationRecord` came from.
///
/// The parser discards `/** ... */` and `//` as lexer trivia, so only the three keyworded forms
/// survive into the AST at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AnnotationForm {
    /// `doc /* ... */` (`ast::DocComment`).
    Documentation,
    /// `comment /* ... */` (`ast::CommentAnnotation`).
    Comment,
    /// `rep <language> "..." /* ... */` (`ast::TextualRepresentation`).
    TextualRepresentation,
}

/// The authored body of one documentation/comment/textual-representation annotating element.
///
/// `element` is the `Comment`/`Documentation`/`TextualRepresentation` declaration that owns the
/// body, locale and language; the namespace that owns it (its declaration `owner`) is the element
/// it documents or, for a comment with no `about` clause, annotates. A namespace may own several,
/// which is why this is a table rather than a field on `DeclarationFacts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocumentationRecord {
    pub(crate) element: DeclarationId,
    pub(crate) form: AnnotationForm,
    pub(crate) locale: Option<NameId>,
    /// The `rep` language string; always `None` for the other two forms.
    pub(crate) language: Option<NameId>,
    pub(crate) text: NameId,
    pub(crate) span: Span,
    pub(crate) body_span: Span,
}

/// Whether a feature value binds (`=`) or assigns (`:=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FeatureValueKind {
    Bind,
    Assign,
}

/// The authored feature value of one declaration (`ast::FeatureValue`).
///
/// Keeps all five authored spellings distinguishable: `= e`, `:= e`, `default = e`, `default := e`,
/// and the operator-less `default e`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FeatureValueRecord {
    pub(crate) declaration: DeclarationId,
    pub(crate) value: DeclarationId,
    pub(crate) result: DeclarationId,
    pub(crate) kind: FeatureValueKind,
    pub(crate) is_default: bool,
    pub(crate) has_operator: bool,
    /// Whether the value is written as an expression body (`default {true}`). Such a value binds
    /// the feature to the Expression itself -- an Evaluation, typically of an expression-typed
    /// feature such as `whileTest : BooleanEvaluation` -- not to the scalar its body evaluates to.
    pub(crate) is_expression_body: bool,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OperatorExpressionKind {
    Index,
    Select,
}

/// One authored SelectExpression or IndexExpression and its canonical result Feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OperatorExpressionRecord {
    pub(crate) expression: DeclarationId,
    pub(crate) result: DeclarationId,
    pub(crate) kind: OperatorExpressionKind,
}

/// One ordered argument Expression owned by an operator expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ExpressionArgumentRecord {
    pub(crate) expression: DeclarationId,
    pub(crate) argument: DeclarationId,
    pub(crate) result: DeclarationId,
    pub(crate) ordinal: u32,
}

/// One authored ConstructorExpression and its canonical result Feature. Its instantiated Type is
/// the settled `InvocationCallee` reference sourced at `expression`; keeping that reference as the
/// sole endpoint owner avoids a parallel type-name projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConstructorExpressionRecord {
    pub(crate) expression: DeclarationId,
    pub(crate) result: DeclarationId,
}

/// One dotted FeatureChainExpression and the anonymous Features that represent its normative
/// result subsetting chain. The final authored member is the settled `MemberAccessOperand`
/// reference sourced at `expression`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FeatureChainExpressionRecord {
    pub(crate) expression: DeclarationId,
    pub(crate) result: DeclarationId,
    pub(crate) input_parameter: DeclarationId,
    pub(crate) source_target: DeclarationId,
    pub(crate) subsetting_chain: DeclarationId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FeatureReferenceExpressionRecord {
    pub(crate) expression: DeclarationId,
    pub(crate) result: DeclarationId,
}

/// Which production applied a metadata feature to its annotated element.
///
/// All four resolve the annotating definition through the identical
/// [`ReferenceKind::MetadataAnnotation`](crate::model::ReferenceKind::MetadataAnnotation) lexical
/// lookup; the distinction is retained because a consumer acting on a model-level tag needs to
/// know how it was written (a prefix keyword carries no body or `about` clause; a `metadata`
/// usage is also a named feature of its owner).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MetadataAnnotationForm {
    /// A `#Tag` usage-prefix keyword or a body-less `#tag` prefix member.
    PrefixKeyword,
    /// An `@Tag { ... }` / `@Tag;` / `metadata Tag { ... }` annotating body member.
    AnnotatingMember,
    /// A `metadata m : Tag;` named feature member (`ast::MetadataUsage`).
    Usage,
}

/// One authored MetadataFeature instance and the Element it annotates.
///
/// The annotation declaration owns its typing reference, its `about` references, and its body.
/// This record owns the opposite endpoint, so consumers never have to infer the annotated
/// Element from containment or from a presentation relationship whose source was rewritten for
/// display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MetadataAnnotationRecord {
    pub(crate) annotation: DeclarationId,
    pub(crate) annotated_element: DeclarationId,
    pub(crate) form: MetadataAnnotationForm,
}

/// Builds the multiplicity fact for a declaration whose parser node carries a `multiplicity` field.
///
/// A declaration with no `[...]` written yields `None`; that is genuinely "no multiplicity
/// authored", distinct from `[*]`, whose upper bound is a `LiteralInfinity`.
///
/// A single-bound `[n]` authors only the `upperBound` (KerML 8.3.4.11: `lowerBound` is null when
/// `bound` has one element); its lower bound is effectively the same value. That effective value
/// is derived here, once, as the record's `lower`, while `bound_spans.lower` stays `None` so the
/// authored form remains distinguishable.
pub(crate) fn multiplicity_facts(
    multiplicity: Option<&Node<Multiplicity>>,
) -> Option<Box<MultiplicityRecord>> {
    multiplicity_record(multiplicity).map(Box::new)
}

/// [`multiplicity_facts`] for an owner that stores the record inline.
pub(crate) fn multiplicity_record(
    multiplicity: Option<&Node<Multiplicity>>,
) -> Option<MultiplicityRecord> {
    let multiplicity = multiplicity?;
    let site = |bound: &Node<Expression>| {
        let mut operands = Vec::new();
        let form = multiplicity_bound_form(&bound.value, &mut operands);
        // The walk stops at the first unsupported node, so what it collected is partial.
        if form == MultiplicityBoundForm::Unsupported {
            operands.clear();
        }
        MultiplicityBoundSite {
            span: bound.span,
            kind: leaf_expression_kind(&bound.value).unwrap_or(DeclarationKind::KermlExpression),
            form,
            operands: operands.into_boxed_slice(),
        }
    };
    let authored_upper = multiplicity.value.upper.as_ref();
    let authored_lower = multiplicity.value.lower.as_deref();
    let upper = multiplicity_bound(authored_upper);
    Some(MultiplicityRecord {
        lower: authored_lower.map_or(upper, multiplicity_bound),
        upper,
        span: multiplicity.value.span,
        bound_spans: Box::new(MultiplicityBoundSpans {
            lower: authored_lower.map(site),
            upper: site(authored_upper),
        }),
    })
}

pub(crate) fn multiplicity_bound(expression: &Node<Expression>) -> MultiplicityBound {
    if matches!(expression.value, Expression::LiteralInfinity) {
        return MultiplicityBound::Unbounded;
    }
    match literal_bound_value(&expression.value) {
        Some(LiteralBoundValue::Integer(value)) => MultiplicityBound::Literal(value),
        Some(LiteralBoundValue::NonInteger) => MultiplicityBound::NonIntegerLiteral,
        None => MultiplicityBound::Expression,
    }
}

/// The value a literal-only multiplicity bound folds to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiteralBoundValue {
    Integer(i64),
    /// A real, string, boolean or null literal: evaluable, but not an integer.
    NonInteger,
}

/// Folds a multiplicity bound expression to a literal integer, or reports that it is not one.
///
/// Deliberately narrow: only an integer literal (optionally parenthesised or signed) is a literal
/// bound.
/// Everything else -- a feature reference, an arithmetic expression, an index -- is published as
/// `MultiplicityBound::Expression` rather than guessed at, because folding it needs operand
/// resolution this fact family does not perform.
pub(crate) fn literal_bound_value(expression: &Expression) -> Option<LiteralBoundValue> {
    match expression {
        Expression::LiteralInteger(value) => Some(LiteralBoundValue::Integer(*value)),
        Expression::LiteralReal(_)
        | Expression::LiteralString(_)
        | Expression::LiteralBoolean(_)
        | Expression::Null => Some(LiteralBoundValue::NonInteger),
        Expression::Sequence { operands, .. } => match operands.value.elements.as_slice() {
            [only] => literal_bound_value(&only.expression.value),
            _ => None,
        },
        // A signed integer literal (`-1`, `+2`) is still a literal-only, model-level-evaluable
        // value; a negative result is a published fact the bound rule rejects.
        Expression::UnaryOp { op, operand } => {
            let negate = match op {
                sysml_v2_parser::ast::UnaryOperator::Plus => false,
                sysml_v2_parser::ast::UnaryOperator::Minus => true,
                sysml_v2_parser::ast::UnaryOperator::Not
                | sysml_v2_parser::ast::UnaryOperator::BitNot => return None,
            };
            match literal_bound_value(&operand.value)? {
                LiteralBoundValue::Integer(value) if negate => {
                    value.checked_neg().map(LiteralBoundValue::Integer)
                }
                value => Some(value),
            }
        }
        _ => None,
    }
}

/// Splits a `definition_prefix`/`usage_prefix` field into its two independent modifier facts.
pub(crate) fn definition_prefix_modifiers(prefix: Option<&DefinitionPrefix>) -> (bool, bool) {
    match prefix {
        Some(DefinitionPrefix::Abstract) => (true, false),
        Some(DefinitionPrefix::Variation) => (false, true),
        None => (false, false),
    }
}

/// The [`Node`]-wrapped spelling of [`definition_prefix_modifiers`], for the definition kinds
/// whose `definition_prefix` slot carries the authored keyword's own span.
pub(crate) fn definition_prefix_node_modifiers(
    prefix: Option<&Node<DefinitionPrefix>>,
) -> (bool, bool) {
    definition_prefix_modifiers(prefix.map(|prefix| &prefix.value))
}

/// Splits the shared `OccurrenceUsagePrefix` (BNF `OccurrenceUsagePrefix`, SysML 564) into the
/// independent modifier facts this model records.
///
/// The occurrence-usage families (`PartUsage`/`ItemUsage`/`PortUsage`/`OccurrenceUsage`) used to
/// carry `usage_prefix`/`is_individual`/`is_reference`/`is_derived`/`is_constant` as five separate
/// fields; upstream folded them into the one component the grammar spells, where presence of the
/// authored keyword's span *is* the property. Callers add the multiplicity keyword facts on top
/// through struct update syntax, since those come from `MultiplicityPart` rather than the prefix.
pub(crate) fn occurrence_prefix_modifiers(prefix: &OccurrenceUsagePrefix) -> DeclarationModifiers {
    let basic = prefix.basic();
    let (is_abstract, variation) = definition_prefix_node_modifiers(
        basic.and_then(|basic| basic.ref_prefix.variance.as_ref()),
    );
    DeclarationModifiers {
        is_abstract,
        variation,
        individual: prefix.individual_span().is_some(),
        derived: basic.is_some_and(|basic| basic.ref_prefix.derived_span.is_some()),
        // `EndUsagePrefix` is the head alternative that excludes every basic slot, so `end` and
        // `ref`/`derived`/`constant`/direction are never both recorded from one prefix.
        end: prefix.end().is_some(),
        reference: basic.is_some_and(|basic| basic.reference_span.is_some()),
        constant: basic.is_some_and(|basic| basic.ref_prefix.constant_span.is_some()),
        ..DeclarationModifiers::default()
    }
}

/// The modifier facts of a bare `BasicUsagePrefix` (SysML BNF 281), for the productions that
/// spell it without the surrounding `OccurrenceUsagePrefix`: `OwnedCrossFeature` and the basic
/// alternative of `UnextendedUsagePrefix`.
pub(crate) fn basic_usage_prefix_modifiers(prefix: &BasicUsagePrefix) -> DeclarationModifiers {
    let (is_abstract, variation) =
        definition_prefix_node_modifiers(prefix.ref_prefix.variance.as_ref());
    DeclarationModifiers {
        is_abstract,
        variation,
        derived: prefix.ref_prefix.derived_span.is_some(),
        reference: prefix.reference_span.is_some(),
        constant: prefix.ref_prefix.constant_span.is_some(),
        ..DeclarationModifiers::default()
    }
}

/// The modifier facts of a `ControlNodePrefix` (SysML BNF `ControlNodePrefix`: `RefPrefix`
/// followed by `individual` and a `PortionKind`). Its direction and portion kind are separate
/// facts (`direction_node_fact`, `portion_kind_node_fact`).
pub(crate) fn control_node_prefix_modifiers(
    prefix: &sysml_v2_parser::ast::ControlNodePrefix,
) -> DeclarationModifiers {
    let (is_abstract, variation) =
        definition_prefix_node_modifiers(prefix.ref_prefix.variance.as_ref());
    DeclarationModifiers {
        is_abstract,
        variation,
        individual: prefix.individual_span.is_some(),
        derived: prefix.ref_prefix.derived_span.is_some(),
        constant: prefix.ref_prefix.constant_span.is_some(),
        ..DeclarationModifiers::default()
    }
}

/// The authored `in`/`out`/`inout` direction of an `OccurrenceUsagePrefix`. Only the
/// `BasicUsagePrefix` head has the slot; an `end`-headed prefix has no direction.
pub(crate) fn occurrence_prefix_direction(
    prefix: &OccurrenceUsagePrefix,
) -> Option<ParameterDirection> {
    direction_node_fact(
        prefix
            .basic()
            .and_then(|basic| basic.ref_prefix.direction.as_ref()),
    )
}

/// Whether an `OccurrenceUsagePrefix` authored the `variation` alternative of its
/// `abstract | variation` slot, which is what makes the usage's typing a variation typing.
pub(crate) fn occurrence_prefix_is_variation(prefix: &OccurrenceUsagePrefix) -> bool {
    matches!(
        prefix
            .basic()
            .and_then(|basic| basic.ref_prefix.variance.as_ref())
            .map(|prefix| prefix.value),
        Some(DefinitionPrefix::Variation)
    )
}

/// The [`Node`]-wrapped spelling of [`direction_fact`], for the prefix components that carry the
/// authored `in`/`out`/`inout` keyword's own span.
pub(crate) fn direction_node_fact(direction: Option<&Node<InOut>>) -> Option<ParameterDirection> {
    direction_fact(direction.map(|direction| &direction.value))
}

/// The [`Node`]-wrapped spelling of [`portion_kind_fact`], for `OccurrenceUsagePrefix::portion`.
pub(crate) fn portion_kind_node_fact(
    kind: Option<&Node<ParserOccurrencePortionKind>>,
) -> Option<PortionKind> {
    portion_kind_fact(kind.map(|kind| &kind.value))
}

pub(crate) fn portion_kind_fact(kind: Option<&ParserOccurrencePortionKind>) -> Option<PortionKind> {
    match kind? {
        ParserOccurrencePortionKind::Snapshot => Some(PortionKind::Snapshot),
        ParserOccurrencePortionKind::Timeslice => Some(PortionKind::Timeslice),
    }
}

/// Maps a bodied KerML classifier's keyword to the metaclass it denotes.
///
/// `assoc` and `association` are the short and spelled-out spellings of one keyword (see
/// `KermlClassifierKeyword`'s own doc comments), so both denote KerML `Association`; every other
/// keyword denotes a distinct metaclass.
pub(crate) fn kerml_classifier_kind(keyword: &KermlClassifierKeyword) -> DeclarationKind {
    match keyword {
        KermlClassifierKeyword::Type => DeclarationKind::KermlType,
        KermlClassifierKeyword::Classifier => DeclarationKind::KermlClassifier,
        // Upstream routed `class` through the shared KerML classifier declaration, deleting the
        // dedicated `ClassDef` node, so this keyword is now the only spelling a `class` reaches
        // and it keeps the `ClassDefinition` kind the dedicated production used to publish.
        // `DeclarationKind::KermlClass` is consequently unreachable.
        KermlClassifierKeyword::Class => DeclarationKind::ClassDefinition,
        KermlClassifierKeyword::Struct => DeclarationKind::KermlStructure,
        KermlClassifierKeyword::Assoc | KermlClassifierKeyword::Association => {
            DeclarationKind::KermlAssociation
        }
        KermlClassifierKeyword::AssocStruct => DeclarationKind::KermlAssociationStructure,
        KermlClassifierKeyword::Datatype => DeclarationKind::KermlDataType,
        KermlClassifierKeyword::Metaclass => DeclarationKind::KermlMetaclass,
        KermlClassifierKeyword::Behavior => DeclarationKind::KermlBehavior,
        KermlClassifierKeyword::Function => DeclarationKind::KermlFunction,
        KermlClassifierKeyword::Predicate => DeclarationKind::KermlPredicate,
        KermlClassifierKeyword::Interaction => DeclarationKind::KermlInteraction,
        KermlClassifierKeyword::Multiplicity => DeclarationKind::KermlMultiplicity,
    }
}

/// Maps a KerML feature member's kind keyword to the metaclass it denotes.
/// The declaration kind a KerML feature member's authored kind keyword names.
///
/// `None` is the keyword-less prefixed spelling (`portion redefines portionOfLife = ...;`), where
/// the grammar implies `Feature`, so it maps to the same kind a written `feature` does.
pub(crate) fn kerml_feature_kind(kind: Option<&Node<KermlFeatureKind>>) -> DeclarationKind {
    match kind.map(|kind| kind.value) {
        None | Some(KermlFeatureKind::Feature) => DeclarationKind::KermlFeature,
        Some(KermlFeatureKind::Step) => DeclarationKind::KermlStep,
        Some(KermlFeatureKind::Expr) => DeclarationKind::KermlExpression,
        Some(KermlFeatureKind::Bool) => DeclarationKind::KermlBooleanExpression,
    }
}

/// Splits `BasicFeaturePrefix` (KerML BNF 577) into the independent modifier facts this model
/// records.
///
/// `var` stays the authored `var` keyword rather than the metamodel's derived `isVariable` (which
/// `const` also sets), matching what [`DeclarationModifiers::var`] has always meant; `const` now
/// lands on `constant`, which the old `is_const` field never reached.
pub(crate) fn basic_feature_prefix_modifiers(prefix: &BasicFeaturePrefix) -> DeclarationModifiers {
    DeclarationModifiers {
        is_abstract: prefix.is_abstract(),
        derived: prefix.is_derived(),
        composite: prefix.is_composite(),
        portion: prefix.is_portion(),
        var: matches!(
            prefix.variability.as_ref().map(|slot| slot.value),
            Some(FeatureVariability::Var)
        ),
        constant: prefix.is_constant(),
        ..DeclarationModifiers::default()
    }
}

/// Splits the shared KerML `FeaturePrefix` (KerML BNF 584) into the independent modifier facts
/// this model records.
///
/// Upstream folded the seven booleans `KermlFeatureMember` used to carry into the choice the
/// grammar writes, so `end`-ness is the alternative taken rather than a flag beside it, and
/// `composite`/`portion` and `var`/`const` are each one slot. The `EndFeaturePrefix` alternative
/// carries no direction, abstractness or portioning at all, which is what makes `in end feature
/// x;` unauthorable rather than merely unparsed (gap 59).
pub(crate) fn kerml_feature_prefix_modifiers(prefix: &FeaturePrefix) -> DeclarationModifiers {
    match &prefix.head {
        FeaturePrefixHead::Basic(basic) => basic_feature_prefix_modifiers(basic),
        FeaturePrefixHead::End { prefix, .. } => DeclarationModifiers {
            end: true,
            constant: prefix.is_constant(),
            ..DeclarationModifiers::default()
        },
    }
}

pub(crate) fn direction_fact(direction: Option<&InOut>) -> Option<ParameterDirection> {
    match direction? {
        InOut::In => Some(ParameterDirection::In),
        InOut::Out => Some(ParameterDirection::Out),
        InOut::InOut => Some(ParameterDirection::InOut),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParserReferenceId {
    pub(crate) document: DocumentIdx,
    pub(crate) local: QualifiedReferenceId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnsupportedFamily {
    PackageMember,
    PartDefinitionMember,
    PartUsageMember,
    AttributeMember,
    RequirementDefinitionMember,
    PortDefinitionMember,
    /// No remaining `PortBodyElement` fallback variant constructs this family (every variant is
    /// now dispatched to a lowering function), but the diagnostic code itself remains part of
    /// `writer.rs`'s exhaustive mapping for schema stability.
    #[allow(dead_code)]
    PortUsageMember,
    ActionDefinitionMember,
    ActionUsageMember,
    /// Shared by `state def` and `state` usage bodies (both use `StateDefBody`/
    /// `StateDefBodyElement` in the typed AST -- there is no separate `StateUsageBody`).
    StateDefinitionMember,
    /// Shared by `connection def` and `connection` usage bodies (both use `ConnectionDefBody`/
    /// `ConnectionDefBodyElement` in the typed AST -- there is no separate `ConnectionUsageBody`).
    ConnectionDefinitionMember,
    /// Shared by `occurrence def` and `occurrence` usage bodies (both share `OccurrenceBodyElement`
    /// -- `OccurrenceDef.body` wraps it in the generic `DefinitionBody`/`DefinitionBodyElement`,
    /// while `OccurrenceUsage.body` (`OccurrenceUsageBody`) holds it directly). Occurrence-specific
    /// semantics -- individual/portion-of-life, time-slicing, snapshot facts, `exhibit`/
    /// `succession`/`satisfy`/`allocate`/connector-end body constructs -- are the out-of-scope
    /// surface for this slice.
    OccurrenceDefinitionMember,
    /// `analysis def` body members not modeled by this slice (subject/actor/objective/first-
    /// succession/return/nested case structure); shares `UseCaseDefBody`/`UseCaseDefBodyElement`
    /// with `case`/`verification` case bodies in the typed AST, but this family name is scoped to
    /// `analysis def` specifically since `analysis` usage lowering is deferred.
    AnalysisCaseDefinitionMember,
    /// `constraint def`/`constraint` usage body members not modeled by this slice (constraint
    /// expression content, nested constraint members). Shared by both forms since
    /// `ConstraintDefBody`/`ConstraintDefBodyElement` is the same typed AST shape for both.
    ConstraintDefinitionMember,
    /// `calc def`/`calc` usage body members not modeled by this slice (calculation expression
    /// content, in/out/return parameters, nested calc structure). Shared by both forms since
    /// `CalcDefBody`/`CalcDefBodyElement` is the same typed AST shape for both.
    CalcDefinitionMember,
    /// `interface def` body members not modeled by this slice; shares the same `end`/`connect`/
    /// attribute/item/port/flow member set as `ConnectionDefinitionMember`, kept as its own family
    /// name so interface def diagnostics stay distinct from connection def ones at the same span
    /// shape.
    InterfaceDefinitionMember,
    /// `view def` body members not modeled by this slice: `render` (`ViewRenderingUsage`),
    /// `filter` (view composition), `expose`/`satisfy` are `view` usage-body-only constructs
    /// (`ViewBodyElement`, not `ViewDefBodyElement`) and don't appear here at all.
    ViewDefinitionMember,
    /// `rendering def` body members not modeled by this slice: shares the same `filter`/`render`
    /// member set as `ViewDefinitionMember` (`RenderingDefBody`/`RenderingDefBodyElement` mirror
    /// `ViewDefBody`/`ViewDefBodyElement` exactly), kept as its own family name so `rendering def`
    /// diagnostics stay distinct from `view def` ones at the same span shape.
    RenderingDefinitionMember,
    /// `case def` body members not modeled by this slice (subject/actor/objective/first-
    /// succession/return/nested case structure); shares `UseCaseDefBody`/`UseCaseDefBodyElement`
    /// with `analysis`/`verification`/`use case` case bodies in the typed AST, but this family
    /// name is scoped to `case def` specifically since `case` usage lowering is deferred.
    CaseDefinitionMember,
    /// `verification def` body members not modeled by this slice; shares the same
    /// `UseCaseDefBody`/`UseCaseDefBodyElement` shape as `CaseDefinitionMember`, kept as its own
    /// family name so verification def diagnostics stay distinct from case/analysis/use-case def
    /// ones at the same span shape.
    VerificationCaseDefinitionMember,
    /// `use case def` body members not modeled by this slice; shares the same `UseCaseDefBody`/
    /// `UseCaseDefBodyElement` shape as `CaseDefinitionMember`, kept as its own family name so use
    /// case def diagnostics stay distinct from case/analysis/verification def ones at the same
    /// span shape.
    UseCaseDefinitionMember,
    /// Members inside a `ref { ... }` body that this slice does not model. A `ref` body is the
    /// general usage-member set (`RefBody = Body<PartUsageBodyElement>`, `UsageBody =
    /// DefinitionBody` per SysML 8.2.2.6.2), so it is dispatched through the same
    /// `lower_part_usage_body_element` walker every other usage body uses; this family keeps its
    /// unsupported members distinguishable from a `part` usage body's. The `ref` declaration
    /// itself (name, typing, redefines, subsets) is lowered via `DeclarationKind::ReferenceUsage`
    /// regardless of what its body holds.
    ReferenceUsageMember,
    /// Members of a KerML `RelationshipBody` (`import`/`dependency`/`alias`/plain `connect`
    /// bodies) that this slice does not model. The body's annotating members are recorded against
    /// the relationship's own declaration; this family covers unmodeled facts of an owned
    /// `feature` member (BNF `RelationshipBody`'s `ownedRelatedElement`).
    RelationshipBodyMember,
    ParserUnsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnsupportedRecord {
    pub(crate) document: DocumentIdx,
    pub(crate) family: UnsupportedFamily,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecoveryRecord {
    pub(crate) document: DocumentIdx,
    pub(crate) span: Span,
}

/// One admitted document's parse product, held by the construction phases and by nothing else.
///
/// `design.md`: a sealed publication holds no parse tree. The tree and the source text are the
/// syntax service's to own; the phases that lower, evaluate and settle facts from them read them
/// through this record, which is dropped at the publication barrier. What survives into the sealed
/// model is [`CanonicalDocument`] -- an identity, a role, and the line index a settled span needs.
#[derive(Debug)]
pub(crate) struct AdmittedDocument {
    pub(crate) identity: Box<str>,
    /// The role this source plays in the build, carried through from the admitted
    /// [`OwnedSourceRecord`]. Library sources participate in one semantic system with workspace
    /// sources, so this is never an admission filter; it is what lets owner-defined projections
    /// report the authored workspace without also reporting the whole standard library.
    pub(crate) role: SourceRole,
    /// The language the source was admitted as. Productions the two languages share (`metadata`)
    /// denote different metaclasses, so lowering reads it.
    pub(crate) language: SourceLanguage,
    /// The digest of the text this tree was parsed from: with the language, the complete key of
    /// this document's lowering product, since the lowering walk reads nothing else.
    pub(crate) digest: ContentDigest,
    pub(crate) parsed: Arc<ParsedDocument>,
    pub(crate) parse_errors: Box<[ParseError]>,
}

/// One document as the sealed publication holds it: no tree, no source text.
#[derive(Debug, Clone)]
pub(crate) struct CanonicalDocument {
    pub(crate) identity: Box<str>,
    /// See [`AdmittedDocument::role`].
    pub(crate) role: SourceRole,
    /// Where each line of the admitted source began, so a settled byte span still projects to a
    /// line/column range once the text itself is gone.
    pub(crate) lines: LineIndex,
}

pub(crate) use crate::positions::LineIndex;

/// An authored identification component; malformed syntax is distinct from an omitted name.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeclaredName {
    #[default]
    Absent,
    Resolved(NameId),
    Malformed,
}

impl DeclaredName {
    pub(crate) fn resolved(self) -> Option<NameId> {
        match self {
            Self::Resolved(name) => Some(name),
            Self::Absent | Self::Malformed => None,
        }
    }
}

impl From<Option<NameId>> for DeclaredName {
    fn from(name: Option<NameId>) -> Self {
        match name {
            Some(name) => Self::Resolved(name),
            None => Self::Absent,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Declaration {
    pub(crate) document: DocumentIdx,
    pub(crate) owner: Option<DeclarationId>,
    pub(crate) name: DeclaredName,
    pub(crate) anonymous_ordinal: Option<u32>,
    pub(crate) kind: DeclarationKind,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MembershipRecord {
    pub(crate) member: DeclarationId,
    pub(crate) kind: MembershipKind,
    pub(crate) visibility: Visibility,
    /// A role authored by the membership production rather than implied by the member metaclass.
    pub(crate) role: Option<MembershipRole>,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthoredReference {
    pub(crate) source: DeclarationId,
    pub(crate) kind: ReferenceKind,
    pub(crate) target: ParserReferenceId,
    pub(crate) path: SymbolPathId,
    /// Exact authored spelling for expression operands, including chain separators.
    pub(crate) operand_spelling: Option<NameId>,
    pub(crate) ordinal: u32,
    pub(crate) import: Option<AuthoredImportFacts>,
    pub(crate) flags: RelationshipFlags,
    /// Typed lookup boundaries in a member-access path. A zero-segment boundary roots
    /// lookup at an owned expression result or resolved callee/cast. Later boundaries
    /// replace the preceding feature's scope with the resolved cast target.
    pub(crate) member_access_narrowings: Box<[MemberAccessNarrowing]>,
    /// For a dotted feature chain (`a::b.c`), the zero-based index of the last path segment of
    /// each KerML chaining feature, in order: a `.` separator ends a chaining feature, while `::`
    /// qualifies within one. Read from the parser's typed separators; empty for an undotted
    /// reference.
    pub(crate) chaining_feature_ends: Box<[u32]>,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MemberAccessNarrowing {
    pub(crate) segment_count: u32,
    pub(crate) target: MemberAccessTarget,
}

/// Lookup starts from a resolved reference (casts/callees) or an owned expression's result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberAccessTarget {
    Reference(AuthoredReferenceId),
    ExpressionResult(DeclarationId),
}

/// One explicitly declared KerML relationship whose source and target are both authored names.
/// The endpoint references remain ordinary resolver inputs; this record is the canonical pairing
/// that prevents either endpoint from being mistaken for a relationship from the enclosing type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AuthoredRelationshipDeclaration {
    pub(crate) kind: ReferenceKind,
    pub(crate) source: AuthoredReferenceId,
    pub(crate) target: AuthoredReferenceId,
    pub(crate) span: Span,
}

pub(crate) struct PendingReference {
    pub(crate) source: DeclarationId,
    pub(crate) kind: ReferenceKind,
    pub(crate) document: DocumentIdx,
    pub(crate) local: QualifiedReferenceId,
    pub(crate) flags: RelationshipFlags,
    pub(crate) span: Span,
    pub(crate) import: Option<AuthoredImportFacts>,
}

/// Which expression grammar an authored expression was written in.
///
/// The two share almost all of their productions, but not all of them: a constraint body admits
/// the comparison and logical operators a calc body does not, and only the constraint traversal
/// builds `EvalNode::Comparison`/`EvalNode::Logical`. Recording which grammar the author wrote in
/// is what lets phase 5 pick the matching traversal without asking the owning declaration's kind
/// to stand in for the syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExpressionGrammar {
    /// A constraint body, an action guard, an assignment right-hand side, a `filter` condition --
    /// anything lowered through `lower_constraint_expression`.
    Constraint,
    /// A calculation body or a `return` value, lowered through `lower_calc_expression`.
    Calc,
}

/// One authored expression, recorded at its site: which document it was written in, which grammar
/// it was written in, where its operand ordinals start, and the expression itself.
///
/// This is an *authored* fact -- what the source says -- and deliberately not a classified one.
/// Lowering used to call `classify_expression` here and
/// store the resulting evaluation shape, which made phase 2 a writer of evaluation's own
/// vocabulary: two phases decided what an expression means, and only one of them was named
/// evaluation. The classification now happens exactly once, in `evaluate/`, over this record.
///
/// `operand_start` is genuinely a lowering-time fact and cannot be recovered later: a view owning
/// two `filter` statements lowers both against the view, so the second condition's operand
/// references are numbered after the first's. Classifying from zero would pair every leaf with the
/// wrong reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthoredExpression {
    /// The document whose parser arena the expression's source-backed nodes belong to. A quantity
    /// literal's unit is a qualified reference into that arena rather than copied text, so the
    /// arena is required to read the expression's value at all.
    pub(crate) document: DocumentIdx,
    pub(crate) grammar: ExpressionGrammar,
    /// The ordinal the expression's first operand reference was lowered under.
    pub(crate) operand_start: u32,
    /// Whether operand references belong to this site or to its owned argument expressions.
    pub(crate) operand_scope: ExpressionOperandScope,
    pub(crate) node: Expression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExpressionOperandScope {
    Local,
    OwnedArguments,
}

/// An evaluation candidate: the declaration a constraint/calc expression belongs to, and the
/// expression as authored.
///
/// Every authored expression is recorded, including shapes evaluation does not support. "This
/// declaration authored an expression whose shape is outside the evaluated slice" and "this
/// declaration authored no expression at all" are different facts, and dropping the first would
/// publish the second in its place -- so the decision is evaluation's to make and to publish, not
/// lowering's to make and to discard.
#[derive(Debug, Clone)]
pub(crate) struct PendingEvaluationFact {
    pub(crate) declaration: DeclarationId,
    pub(crate) expression: AuthoredExpression,
}

/// One authored unit token: the `kg` in `10 [kg]`.
///
/// Kept apart from the quantity value it qualifies. The value carries the token's spelling because
/// a consumer rendering `10 [kg]` needs it; this record carries the token's *identity site* -- the
/// document and the exact range inside the brackets -- which is what a diagnostic about the unit
/// must point at. Neither is derivable from the other.
#[derive(Debug, Clone)]
pub(crate) struct AuthoredUnitToken {
    /// The declaration whose expression the token was written in.
    pub(crate) declaration: DeclarationId,
    pub(crate) document: DocumentIdx,
    /// Authored order within `declaration`, left to right, assigned in lockstep with lowering.
    pub(crate) ordinal: u32,
    /// The token exactly as the author wrote it, never normalized to a canonical unit identity.
    pub(crate) text: NameId,
    /// The token's own range: the text between `[` and `]`, excluding the brackets.
    pub(crate) span: Span,
    /// The ordinal of the `QuantityUnit` reference of `declaration` that names this unit. `None`
    /// for a compound unit, which is not one name.
    pub(crate) reference: Option<u32>,
}

/// Which member form a `filter` statement was written in.
///
/// The rule that a filter condition must be Boolean is authored per SysML §on view definitions; a
/// package-level `filter` is the import-filtering production and is a different statement with a
/// different owner. Recording the form is what lets a rule address one of them without asking the
/// owner's metaclass to stand in for the syntax the author used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilterForm {
    /// A `filter` inside a `view def` or `view` body.
    View,
    /// A `filter` inside a `rendering def` body.
    Rendering,
    /// A `filter` written directly in a package body, filtering its imports.
    PackageImport,
}

/// One authored `filter` condition.
///
/// A filter's condition is lowered against its owning declaration rather than a declaration of its
/// own -- the parser gives it no identity, and minting one would invent an element the author did
/// not write -- so it needs its own fact to carry the range and the authored expression a rule
/// about *this* condition must read.
#[derive(Debug, Clone)]
pub(crate) struct AuthoredFilterCondition {
    /// The view, rendering or package the filter is written in.
    pub(crate) owner: DeclarationId,
    pub(crate) document: DocumentIdx,
    pub(crate) form: FilterForm,
    /// The condition expression's own range.
    pub(crate) span: Span,
    pub(crate) expression: AuthoredExpression,
    pub(crate) predicate: FilterPredicate,
}

/// Candidate-dependent portion of a view condition. Unlike ordinary constant evaluation, an
/// `@Metadata` test has no truth value until an exposed element is supplied.
#[derive(Debug, Clone)]
pub(crate) enum FilterPredicate {
    Boolean(bool),
    Metadata(u32),
    Not(Box<FilterPredicate>),
    And(Box<FilterPredicate>, Box<FilterPredicate>),
    Or(Box<FilterPredicate>, Box<FilterPredicate>),
    Unsupported,
}

/// One authored invocation, paired with the callee reference that names what it invokes.
///
/// The argument count is a property of the call site and exists nowhere else: the callee's own
/// declaration says how many parameters it has, and the resolved reference says which callee it
/// is, but only this record says how many arguments were written.
#[derive(Debug, Clone)]
pub(crate) struct AuthoredInvocation {
    /// The declaration the invocation was written in.
    pub(crate) declaration: DeclarationId,
    pub(crate) document: DocumentIdx,
    /// The `ReferenceKind::InvocationCallee` reference naming the callee, so the settled callee is
    /// read from that reference's resolution outcome rather than re-resolved here.
    pub(crate) callee: AuthoredReferenceId,
    /// How many arguments the author wrote.
    pub(crate) argument_count: u32,
    /// The invocation expression's own range.
    pub(crate) span: Span,
}

/// One `assign` (SysML `AssignmentActionUsage`) and the Features its target parameter owns.
///
/// The SysML grammar (`AssignmentTargetMember`/`TargetParameter`/`TargetFeature`/
/// `TargetAccessedFeatureMember`) gives an AssignmentActionUsage a first input parameter, the
/// `target`, whose first owned Feature is the `startingAt` feature and whose first owned Feature
/// in turn is the `accessedFeature`. Lowering mints all three, so
/// `checkAssignmentActionUsageStartingAtRedefinition`,
/// `checkAssignmentActionUsageAccessedFeatureRedefinition` and
/// `checkAssignmentActionUsageReferentRedefinition` each have a Feature to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct AssignmentRecord {
    /// The AssignmentActionUsage.
    pub(crate) assignment: DeclarationId,
    /// Its first parameter, `target`.
    pub(crate) target_parameter: DeclarationId,
    /// The first owned Feature of `target`.
    pub(crate) starting_at: DeclarationId,
    /// The first owned Feature of `startingAt`.
    pub(crate) accessed_feature: DeclarationId,
    /// The reference naming the assignment's `referent` (the `AssignTarget` reference of a bare
    /// target, the member-access reference of a dotted one), sourced at `assignment`. `None` when
    /// the authored target is a shape lowering does not resolve, so the referent is unknown.
    pub(crate) referent: Option<AuthoredReferenceId>,
}

pub(crate) use sysml_contract::TriggerKind as TriggerInvocationKind;

/// The literal kind of a literal argument, as the parser types it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum LiteralKind {
    Boolean,
    Integer,
    Real,
    String,
    Null,
}

/// The argument of a [`TriggerInvocationRecord`], as far as its syntax settles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TriggerArgument {
    /// A literal, whose `LiteralExpression` result type the literal kind fixes.
    Literal(LiteralKind),
    /// A feature reference: the `ExpressionOperand` reference sourced at the trigger expression,
    /// whose settled feature's types are the argument's result types.
    FeatureReference(AuthoredReferenceId),
    /// Any other expression, whose result type this publication does not derive.
    Other,
}

/// One `accept when|at|after <argument>` trigger, lowered as its own SysML
/// `TriggerInvocationExpression` element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TriggerInvocationRecord {
    /// The TriggerInvocationExpression element.
    pub(crate) expression: DeclarationId,
    pub(crate) argument: TriggerArgument,
}

/// What an expression the source writes leaves out of the publication when lowering does not
/// represent it as its own Expression element with its grammar-defined parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum UnloweredExpression {
    /// The expression is not an element at all (an operator, a feature reference or a feature
    /// chain nested in another expression, or written directly in a constraint, calculation,
    /// guard or other body), so neither it, its `result` nor its parameters exist.
    Element,
    /// The expression is its own element -- the value Expression of a FeatureValue, with its
    /// `result`, or a MetadataAccessExpression -- but its owned operands (an
    /// OperatorExpression's `ArgumentMember`s, a metadata access's referenced element) are not
    /// lowered.
    Parameters,
}

/// One evaluation site whose authored expression includes an [`UnloweredExpression`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct UnloweredExpressionSite {
    pub(crate) site: DeclarationId,
    pub(crate) kind: UnloweredExpression,
}

/// Which instantiation expression an argument Feature belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstantiationForm {
    /// An `InvocationExpression`: the argument is an `in` parameter of the expression.
    Invocation,
    /// A `ConstructorExpression`: the argument is an `in` feature of the expression's result.
    Constructor,
}

/// The lowering role of an instantiation-expression argument Feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InstantiationArgument {
    pub(crate) form: InstantiationForm,
    /// Zero-based authored argument position.
    pub(crate) position: u32,
    /// The author named the parameter (`f(x = a)`); a positional argument's redefinition is
    /// implied by its position instead.
    pub(crate) named: bool,
}
