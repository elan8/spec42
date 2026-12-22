//! Shared settled-expression records and the published resolved-expression contract.
//!
//! [`crate::EvaluationState`] is *terminal*: a constraint body with a free variable is
//! [`crate::EvaluationState::NonConstant`] and there is no way to ask what its structure is. This
//! contract is the other half -- the resolved shape of the same authored expression, for a
//! consumer that has to *interpret* a model (assemble equations, emit interface stubs, drive an
//! external solver) rather than fold it to a scalar.
//!
//! It adds no evaluation. Resolution retains these trees and publishes their authored structure;
//! explicit contextual queries also bind inherited bodies before publication. Every feature
//! reference paired with the specific inherited or redefined feature it names, every operator kept,
//! and a shape outside the published slice reported as [`ExpressionNodeKind::Unsupported`] rather
//! than dropped -- the same precedent [`crate::EvaluationState::Unsupported`] sets.
//!
//! The tree is a flat arena. A `Box`-recursive owned tree would allocate per node on every
//! keystroke and pin the authority's node layout; instead [`PublishedExpression::nodes`] is one
//! owned slice and a child is named by its `u32` index into it, the same shape the scope and
//! type indexes use.

use crate::model::{AuthoredReferenceId, DeclarationId, DocumentIdx, NameId};
use crate::{EvaluatedScalar, SourceLocation, SymbolId};

/// One element's authored expression, resolved and settled.
///
/// [`Self::outcome`] says whether there is a tree to read; when it is
/// [`ExpressionOutcome::Resolved`], [`Self::root`] indexes the top node of [`Self::nodes`].
#[derive(Debug, Clone, PartialEq)]
pub struct PublishedExpression {
    pub element: SymbolId,
    pub outcome: ExpressionOutcome,
    /// Static result types, independent of a computed scalar value. Ambiguity retains
    /// the applicable function identities rather than choosing an overload.
    pub result_typing: ExpressionResultTyping,
    /// The expression's nodes in a flat arena, children named by index. Empty unless
    /// [`Self::outcome`] is [`ExpressionOutcome::Resolved`].
    pub nodes: Box<[ExpressionNode]>,
    /// The index of the root node in [`Self::nodes`], or `None` when there is no tree.
    pub root: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionResultTyping {
    NotApplicable,
    Resolved(Box<[SymbolId]>),
    Unresolved,
    Ambiguous(Box<[SymbolId]>),
    Unsupported,
}

impl ExpressionResultTyping {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotApplicable => "not-applicable",
            Self::Resolved(_) => "resolved",
            Self::Unresolved => "unresolved",
            Self::Ambiguous(_) => "ambiguous",
            Self::Unsupported => "unsupported",
        }
    }
}

/// An expression interpreted in a specific inheriting type or usage. Source locations and
/// `authored_element` retain provenance; feature targets reflect the effective context.
#[derive(Debug, Clone, PartialEq)]
pub struct PublishedContextualExpression {
    pub context: SymbolId,
    pub authored_element: SymbolId,
    pub expression: PublishedExpression,
    /// Evaluation after substituting the effective bindings of this context. The
    /// authored declaration's evaluation remains unchanged.
    pub evaluation: crate::EvaluationState,
    pub unbound_inputs: Box<[PublishedUnboundInput]>,
}

/// An attribute read by contextual evaluation whose effective feature has no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedUnboundInput {
    /// The operand's spelling in the authored expression, including any feature chain.
    pub authored: crate::TextId,
    pub feature: SymbolId,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ContextualExpressionOutcome {
    /// A selected body, including an explicit unsupported shape when no tree can be offered.
    Resolved(PublishedContextualExpression),
    /// Multiple effective redefinitions or inherited bodies; no single tree is asserted.
    Ambiguous(Box<[SymbolId]>),
}

/// Whether an element has a resolved expression tree, and why not when it does not.
///
/// "This element authored no expression" is a different fact from "this element authored an
/// expression whose shape is outside the published slice", so the two are separate variants. A
/// publication that did not converge is reported by the enclosing [`crate::QueryOutcome`]'s
/// completeness, not here: an unresolved operand still has a place in the tree with no target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpressionOutcome {
    /// The element carries no constraint, calc, or value expression.
    NotApplicable,
    /// The element authored an expression and its resolved tree is in [`PublishedExpression::nodes`].
    Resolved,
    /// The element authored an expression whose syntactic shape is outside the published slice, so
    /// no tree is offered. Matches [`crate::EvaluationState::Unsupported`].
    Unsupported,
}

impl ExpressionOutcome {
    /// A stable kebab-case name, for snapshot output.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotApplicable => "not-applicable",
            Self::Resolved => "resolved",
            Self::Unsupported => "unsupported",
        }
    }
}

/// One node of a resolved expression tree.
#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionNode {
    pub kind: ExpressionNodeKind,
    /// The node's own source span, so a consumer can point a message at exactly this operator,
    /// literal, or reference.
    pub location: SourceLocation,
}

/// What one resolved expression node is.
///
/// This slice structures literals, feature references, scalar operators, invocations, sequences
/// and meta casts. Structured representation does not imply execution. Shapes it does not
/// model yet -- a `select` / `collect` body, a constructor, an index expression or a type check --
/// are [`Self::Unsupported`] nodes that still list their subtree's
/// resolved nodes, so a consumer sees *what* an unmodelled operator ranges over without this crate
/// claiming a structure it has not settled.
#[derive(Debug, Clone, PartialEq)]
pub enum ExpressionNodeKind {
    /// An invocation preserves its callee and authored argument order without claiming execution.
    Invocation {
        callee: u32,
        arguments: Box<[u32]>,
    },
    Sequence {
        elements: Box<[u32]>,
    },
    MetaCast {
        operand: u32,
        metaclass: u32,
    },
    /// A literal value written in the source (`3`, `true`, `1.5`, `"x"`, `10 [kg]`).
    Literal(crate::EvaluatedScalar),
    /// A reference to a feature, resolved to the specific one it names.
    ///
    /// `symbol` is `None` when the operand reference did not resolve, is ambiguous, or is
    /// unsupported -- the reference exists but its target is not a single settled feature.
    /// `authored` is the qualified name exactly as written; it is materialised here because a
    /// `PublishedExpression` is a boundary answer, not the authority's storage.
    FeatureReference {
        symbol: Option<SymbolId>,
        authored: Box<str>,
    },
    /// A prefix or infix operator over its operands: `[left, right]` for an infix operator,
    /// `[operand]` for a prefix one. Operand order is authored order.
    Operator {
        operator: ExpressionOperator,
        operands: Box<[u32]>,
    },
    /// A shape this slice does not structure. `children` lists the subtree's nodes (its resolved
    /// feature references and any operators over them), so nothing resolved is lost even though
    /// the shape itself is not yet named.
    Unsupported {
        children: Box<[u32]>,
    },
}

/// A resolved expression operator, mirrored from the parser's operator vocabulary so the facade
/// publishes no parser type. Spellings match the authored source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpressionOperator {
    // Comparison
    Equal,
    NotEqual,
    IdenticalTo,
    NotIdenticalTo,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    // Arithmetic
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,
    // Boolean
    And,
    Or,
    Xor,
    Implies,
    // Prefix
    Negate,
    Not,
}

impl ExpressionOperator {
    /// The operator's authored spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Equal => "==",
            Self::NotEqual => "!=",
            Self::IdenticalTo => "===",
            Self::NotIdenticalTo => "!==",
            Self::Less => "<",
            Self::LessOrEqual => "<=",
            Self::Greater => ">",
            Self::GreaterOrEqual => ">=",
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
            Self::Modulo => "%",
            Self::Power => "^",
            Self::And => "and",
            Self::Or => "or",
            Self::Xor => "xor",
            Self::Implies => "implies",
            Self::Negate => "-",
            Self::Not => "not",
        }
    }
}

// Shared semantic records. Index construction owns binding and static typing;
// evaluation consumes these frozen records at the contextual-evaluation barrier.
/// One node of a settled tree, before its span and target are projected onto the published
/// contract. `span`/`document` become a `SourceLocation` and `target` a `SymbolId` at query time,
/// exactly as `SettledUnit` is projected onto `AuthoredUnit`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RawExpressionNode {
    pub(crate) kind: RawExpressionNodeKind,
    pub(crate) span: sysml_v2_parser::ast::Span,
    pub(crate) operator_span: Option<sysml_v2_parser::ast::Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RawExpressionNodeKind {
    Invocation {
        callee: u32,
        arguments: Box<[u32]>,
    },
    Sequence {
        elements: Box<[u32]>,
    },
    MetaCast {
        operand: u32,
        metaclass: u32,
    },
    Literal(EvaluatedScalar),
    FeatureReference {
        target: Option<DeclarationId>,
        authored: Box<str>,
        reference: Option<AuthoredReferenceId>,
    },
    Operator {
        operator: ExpressionOperator,
        operands: Box<[u32]>,
    },
    Unsupported {
        children: Box<[u32]>,
    },
}

/// The settled resolved-expression tree of one declaration.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResolvedExpressionRow {
    pub(crate) result_typing: RawResultTyping,
    pub(crate) outcome: ExpressionOutcome,
    pub(crate) document: DocumentIdx,
    /// Contexts share the authored arena until canonical binding changes a target.
    pub(crate) nodes: std::sync::Arc<[RawExpressionNode]>,
    pub(crate) root: Option<u32>,
}

#[derive(Debug)]
pub(crate) struct ContextualExpressionRow {
    pub(crate) authored: DeclarationId,
    pub(crate) effective: DeclarationId,
    pub(crate) result: ContextualExpressionResult,
    evaluation: ContextualEvaluation,
}

/// A contextual row's settled evaluation. A large workspace holds one row per inherited expression
/// and context, and most settle `NonConstant` with no unit and no unbound input. Those, and the
/// unsettled `NotRun`, are stored inline; every other combination is boxed.
#[derive(Debug)]
enum ContextualEvaluation {
    NotRun,
    NonConstant,
    State(Box<crate::EvaluationState>),
    Full(Box<SettledContextualEvaluation>),
}

#[derive(Debug)]
struct SettledContextualEvaluation {
    state: crate::EvaluationState,
    resolved_unit: Option<DeclarationId>,
    unbound_inputs: Box<[UnboundInput]>,
}

static NOT_RUN: crate::EvaluationState = crate::EvaluationState::NotRun;
static NON_CONSTANT: crate::EvaluationState = crate::EvaluationState::NonConstant;

impl ContextualExpressionRow {
    /// A row whose evaluation has not been settled yet ([`crate::EvaluationState::NotRun`]).
    pub(crate) fn unsettled(
        authored: DeclarationId,
        effective: DeclarationId,
        result: ContextualExpressionResult,
    ) -> Self {
        Self {
            authored,
            effective,
            result,
            evaluation: ContextualEvaluation::NotRun,
        }
    }

    pub(crate) fn evaluation(&self) -> &crate::EvaluationState {
        match &self.evaluation {
            ContextualEvaluation::NotRun => &NOT_RUN,
            ContextualEvaluation::NonConstant => &NON_CONSTANT,
            ContextualEvaluation::State(state) => state,
            ContextualEvaluation::Full(settled) => &settled.state,
        }
    }

    pub(crate) fn resolved_unit(&self) -> Option<DeclarationId> {
        match &self.evaluation {
            ContextualEvaluation::Full(settled) => settled.resolved_unit,
            _ => None,
        }
    }

    pub(crate) fn unbound_inputs(&self) -> &[UnboundInput] {
        match &self.evaluation {
            ContextualEvaluation::Full(settled) => &settled.unbound_inputs,
            _ => &[],
        }
    }

    pub(crate) fn settle_evaluation(
        &mut self,
        state: crate::EvaluationState,
        resolved_unit: Option<DeclarationId>,
        unbound_inputs: Box<[UnboundInput]>,
    ) {
        self.evaluation = if resolved_unit.is_some() || !unbound_inputs.is_empty() {
            ContextualEvaluation::Full(Box::new(SettledContextualEvaluation {
                state,
                resolved_unit,
                unbound_inputs,
            }))
        } else {
            match state {
                crate::EvaluationState::NotRun => ContextualEvaluation::NotRun,
                crate::EvaluationState::NonConstant => ContextualEvaluation::NonConstant,
                state => ContextualEvaluation::State(Box::new(state)),
            }
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct UnboundInput {
    pub(crate) authored: NameId,
    pub(crate) feature: DeclarationId,
}

#[derive(Debug)]
pub(crate) enum ContextualExpressionResult {
    Resolved(ContextualTree),
    Ambiguous(Box<[DeclarationId]>),
    Unresolved,
}

/// A contextual row's resolved tree, read through
/// [`crate::index::resolved_expressions::ResolvedExpressionIndex::contextual_tree`].
#[derive(Debug)]
pub(crate) enum ContextualTree {
    /// Exactly the body row of the contextual row's `authored` element.
    Authored,
    /// The authored body row's tree, with this settled typing in place of the body's.
    Retyped(RawResultTyping),
    /// A tree whose bound targets differ from the authored body row's.
    Rebound(Box<ResolvedExpressionRow>),
}

/// One contextual row's resolved tree and settled typing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ContextualTreeRef<'a> {
    pub(crate) result_typing: &'a RawResultTyping,
    pub(crate) outcome: ExpressionOutcome,
    pub(crate) document: DocumentIdx,
    pub(crate) nodes: &'a std::sync::Arc<[RawExpressionNode]>,
    pub(crate) root: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RawResultTyping {
    Unsettled,
    Resolved(Box<[DeclarationId]>),
    Unresolved,
    Ambiguous(Box<[DeclarationId]>),
    Unsupported,
}
