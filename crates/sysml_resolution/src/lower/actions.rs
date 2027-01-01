//! Phase 2 lowering — behaviour: action definitions and usages, control nodes, flows, performs.

use crate::lower::facts::control_node_prefix_modifiers;
use crate::lower::facts::definition_prefix_modifiers;
use crate::lower::facts::definition_prefix_node_modifiers;
use crate::lower::facts::direction_fact;
use crate::lower::facts::direction_node_fact;
use crate::lower::facts::multiplicity_facts;
use crate::lower::facts::multiplicity_record;
use crate::lower::facts::portion_kind_node_fact;
use crate::lower::facts::DeclarationFacts;
use crate::lower::facts::DeclarationModifiers;
use crate::lower::facts::ParameterDirection;
use crate::lower::facts::PendingReference;
use crate::lower::facts::RelationshipFlags;
use crate::lower::facts::SuccessionEndMultiplicities;
use crate::lower::facts::SuccessionGuard;
use crate::lower::facts::ThenSource;
use crate::lower::facts::UnsupportedFamily;
use crate::lower::kerml::kerml_bare_end_multiplicity;
use crate::lower::SemanticModelBuilder;
use crate::model::AuthoredReferenceId;
use crate::model::ConstructionError;
use crate::model::DeclarationId;
use crate::model::DeclarationKind;
use crate::model::DocumentIdx;
use crate::model::MembershipKind;
use crate::model::ReferenceKind;
use crate::model::Visibility;
use sysml_v2_parser::ast::{
    ActionBodyParameter, ActionBranchBody, ActionDef, ActionDefBody, ActionDefBodyElement,
    ActionUsage as ParserActionUsage, ActionUsageBody, ActionUsageBodyElement, ActionUsageKeyword,
    AssignStmt, DefinitionBody, DefinitionBodyElement, Expression, FirstMergeBody,
    FirstMergeBodyElement, FirstStmt, FlowDeclaration, FlowDef, FlowUsage, FlowUsageKind, ForLoop,
    GuardedSuccession, IfStmt, MembershipKind as ParserMembershipKind, Node,
    Perform as ParserPerform, PerformActionTarget, PerformBody, PerformBodyElement,
    PerformInOutBinding, SendPayload, Span, SuccessionUsage, TerminateStmt, ThenAction, ThenTarget,
    TransitionAccept, UsageDeclaration,
};

impl SemanticModelBuilder {
    /// Lowers an `action def` (BNF ActionDefinition), mirroring `lower_part_def`: ownership,
    /// membership, an optional `:>` specialization relationship, and owned declarations.
    /// Behavioral/control-flow body elements (parameters, succession, decision/merge/fork/join,
    /// accept/send, perform, assign, loops) are explicitly out of scope; unrecognized body
    /// elements fall through to `unsupported_action_definition_member` via
    /// `lower_action_def_body`.
    pub(crate) fn lower_action_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ActionDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.value.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::ActionDefinition,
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
        self.lower_action_def_body(document, declaration, &node.value.body)
    }

    /// Lowers the `ActionDefBody` shared by `action def` and by an `action` usage's own owned
    /// members (BNF `ActionDefBodyElement`): recognized owned members are nested action usages
    /// and `item` usages (BNF `StructureUsageMember` shape, see `crate::ast::ItemUsage`);
    /// everything else -- in/out parameters, `first`/`then` succession, decision/merge/fork/join,
    /// accept/send, perform, assign, loops -- falls through to
    /// `unsupported_action_definition_member`. This is the genuinely out-of-scope
    /// behavioral/control-flow surface for this slice.
    pub(crate) fn lower_action_def_body(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        body: &ActionDefBody,
    ) -> Result<(), ConstructionError> {
        let ActionDefBody::Brace { elements, .. } = body else {
            return Ok(());
        };
        for element in elements {
            // A body-less `#tag` prefix (`#refinement dependency X to Y;`, `#Tag action a;`) is a
            // standalone sibling that annotates the member immediately after it.
            match &element.value {
                ActionDefBodyElement::MetadataKeywordUsage(keyword)
                    if keyword.value.body.is_none() =>
                {
                    self.buffer_prefix_metadata_keyword(
                        Some(owner),
                        UnsupportedFamily::ActionDefinitionMember,
                        keyword,
                    );
                }
                _ => self.lower_prefixable_member(document, Some(owner), element.span, |this| {
                    this.lower_action_def_body_element(document, owner, element)
                })?,
            }
        }
        self.flush_pending_prefix_metadata(document);
        Ok(())
    }

    /// Lowers one `ActionDefBodyElement`, wherever the grammar puts one: the members of an
    /// `ActionDefBody`, and the single brace-less member an `if` branch may be written as
    /// (`ActionBranchBody::Shorthand`). See `lower_action_def_body`'s doc comment for the per-arm
    /// recognized/unsupported shape.
    pub(crate) fn lower_action_def_body_element(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        element: &Node<ActionDefBodyElement>,
    ) -> Result<(), ConstructionError> {
        match &element.value {
            ActionDefBodyElement::ExtendedDefinition(node) => {
                self.lower_extended_definition(document, Some(owner), node)?;
            }
            ActionDefBodyElement::Package(node) => {
                self.lower_package(document, Some(owner), node)?
            }
            ActionDefBodyElement::LibraryPackage(node) => {
                self.lower_library_package(document, Some(owner), node)?
            }
            ActionDefBodyElement::ConstraintUsage(node) => {
                self.lower_constraint_usage(document, Some(owner), node)?;
            }
            ActionDefBodyElement::ExtendedUsage(node) => {
                self.lower_extended_usage(document, Some(owner), node)?;
            }
            ActionDefBodyElement::PartDef(node) => {
                self.lower_part_def(document, Some(owner), node)?;
            }
            ActionDefBodyElement::ItemDef(node) => {
                self.lower_item_def(document, Some(owner), node)?;
            }
            ActionDefBodyElement::ViewDef(node) => {
                self.lower_view_def(document, Some(owner), node)?;
            }
            ActionDefBodyElement::RenderingDef(node) => {
                self.lower_rendering_def(document, Some(owner), node)?;
            }
            ActionDefBodyElement::ViewpointDef(node) => {
                self.lower_viewpoint_def(document, Some(owner), node)?;
            }
            ActionDefBodyElement::CaseUsage(node) => {
                self.lower_case_usage(document, Some(owner), node)?;
            }
            ActionDefBodyElement::AnalysisCaseUsage(node) => {
                self.lower_analysis_case_usage(document, Some(owner), node)?;
            }
            ActionDefBodyElement::VerificationCaseUsage(node) => {
                self.lower_verification_case_usage(document, Some(owner), node)?;
            }
            ActionDefBodyElement::UseCaseUsage(node) => {
                self.lower_use_case_usage(document, Some(owner), node)?;
            }
            ActionDefBodyElement::Error(error) => {
                self.push_recovery(document, error.span);
            }
            ActionDefBodyElement::Import(node) => {
                // New upstream member kind: kept visible as unsupported rather than dropped.
                self.push_unsupported(
                    document,
                    UnsupportedFamily::ActionDefinitionMember,
                    node.span,
                );
            }
            ActionDefBodyElement::VariantUsage(node) => {
                // New upstream member kind: kept visible as unsupported rather than dropped.
                self.push_unsupported(
                    document,
                    UnsupportedFamily::ActionDefinitionMember,
                    node.span,
                );
            }
            ActionDefBodyElement::ActionUsage(action_usage) => {
                self.lower_action_usage(document, Some(owner), action_usage)?;
            }
            ActionDefBodyElement::ItemUsage(item_usage) => {
                self.lower_item_usage(document, Some(owner), item_usage)?;
            }
            ActionDefBodyElement::MetadataUsage(metadata_usage) => {
                self.lower_metadata_usage(document, Some(owner), metadata_usage)?;
            }
            ActionDefBodyElement::StateUsage(state_usage) => {
                self.lower_state_usage(document, Some(owner), state_usage)?;
            }
            ActionDefBodyElement::Transition(transition) => {
                self.lower_transition(document, owner, transition)?;
            }
            ActionDefBodyElement::OccurrenceUsage(occurrence_usage) => {
                self.lower_occurrence_usage(document, Some(owner), occurrence_usage)?;
            }
            ActionDefBodyElement::ViewUsage(view) => {
                self.lower_view_usage(document, Some(owner), view)?;
            }
            ActionDefBodyElement::PartUsage(part_usage) => {
                self.lower_part_usage(document, Some(owner), part_usage)?;
            }
            ActionDefBodyElement::GuardedSuccession(guarded) => {
                self.lower_guarded_succession(
                    document,
                    owner,
                    UnsupportedFamily::ActionDefinitionMember,
                    guarded,
                )?;
            }
            ActionDefBodyElement::FirstStmt(first_stmt) => {
                self.lower_first_stmt(
                    document,
                    owner,
                    UnsupportedFamily::ActionDefinitionMember,
                    first_stmt,
                )?;
            }
            ActionDefBodyElement::InOutDecl(param) => {
                self.lower_parameter_declaration(
                    document,
                    Some(owner),
                    UnsupportedFamily::ActionDefinitionMember,
                    param,
                )?;
            }
            ActionDefBodyElement::Perform(perform) => {
                self.lower_perform(document, Some(owner), perform)?;
            }
            ActionDefBodyElement::Annotating(member) => {
                self.lower_annotating_member(
                    document,
                    Some(owner),
                    UnsupportedFamily::ActionDefinitionMember,
                    member,
                )?;
            }
            ActionDefBodyElement::Bind(node) => {
                self.lower_bind(
                    document,
                    owner,
                    UnsupportedFamily::ActionDefinitionMember,
                    node,
                )?;
            }
            ActionDefBodyElement::AssertConstraint(node) => {
                self.lower_assert_constraint_member(document, owner, node)?
            }
            ActionDefBodyElement::RefDecl(node) => {
                self.lower_ref_decl(document, Some(owner), node)?;
            }
            ActionDefBodyElement::MergeStmt(node) => self.lower_first_merge_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                DeclarationKind::Merge,
                node.span,
                node.value.declaration.as_ref(),
                &node.value.prefix,
                &node.value.body,
            )?,
            ActionDefBodyElement::DecisionStmt(node) => self.lower_first_merge_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                DeclarationKind::Decide,
                node.span,
                node.value.declaration.as_ref(),
                &node.value.prefix,
                &node.value.body,
            )?,
            ActionDefBodyElement::JoinStmt(node) => self.lower_first_merge_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                DeclarationKind::Join,
                node.span,
                node.value.declaration.as_ref(),
                &node.value.prefix,
                &node.value.body,
            )?,
            ActionDefBodyElement::ForkStmt(node) => self.lower_first_merge_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                DeclarationKind::Fork,
                node.span,
                node.value.declaration.as_ref(),
                &node.value.prefix,
                &node.value.body,
            )?,
            ActionDefBodyElement::ThenAction(node) => {
                self.lower_then_action(
                    document,
                    owner,
                    UnsupportedFamily::ActionDefinitionMember,
                    node,
                )?;
            }
            ActionDefBodyElement::FlowUsage(node) => {
                self.lower_flow_usage(document, owner, node)?
            }
            ActionDefBodyElement::TerminateStmt(node) => self.lower_terminate_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                node,
            )?,
            ActionDefBodyElement::DefaultReferenceUsage(node) => {
                self.lower_default_reference_usage(
                    document,
                    Some(owner),
                    UnsupportedFamily::ActionDefinitionMember,
                    node,
                )?;
            }
            ActionDefBodyElement::WhileStmt(node) => self.lower_while_or_loop_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                DeclarationKind::While,
                node.span,
                Some(&node.value.condition),
                &node.value.body,
                node.value.until.as_ref(),
                &node.value.prefix,
            )?,
            ActionDefBodyElement::LoopStmt(node) => self.lower_while_or_loop_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                DeclarationKind::Loop,
                node.span,
                None,
                &node.value.body,
                node.value.until.as_ref(),
                &node.value.prefix,
            )?,
            ActionDefBodyElement::IfStmt(node) => self.lower_if_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                node.span,
                &node.value,
            )?,
            ActionDefBodyElement::Assign(node) => self.lower_assign_stmt(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                node.span,
                &node.value,
            )?,
            ActionDefBodyElement::ForLoop(node) => self.lower_for_loop(
                document,
                owner,
                UnsupportedFamily::ActionDefinitionMember,
                node.span,
                &node.value,
            )?,
            ActionDefBodyElement::AttributeUsage(node) => {
                self.lower_attribute_usage(document, Some(owner), node)?;
            }
            ActionDefBodyElement::CalcUsage(node) => {
                self.lower_calc_usage(document, Some(owner), node)?;
            }
            ActionDefBodyElement::ActionDef(node) => {
                self.lower_action_def(document, Some(owner), node)?;
            }
            ActionDefBodyElement::Dependency(node) => {
                self.lower_dependency(document, Some(owner), node)?;
            }
            ActionDefBodyElement::MetadataKeywordUsage(_) => self.push_unsupported(
                document,
                UnsupportedFamily::ActionDefinitionMember,
                element.span,
            ),
        }
        Ok(())
    }

    /// Lowers a package/definition/usage-level `action` feature member (BNF ActionUsage), e.g.
    /// `action validateRoute;` or `action a : SomeAction;`, mirroring `lower_part_usage`.
    /// `ActionUsage`'s typing is a structured `TypingRelationship` (like `PartUsage.typing`), not
    /// a bare `QualifiedReferenceId`. Its typed `accept` suffix is retained as an
    /// `AcceptActionUsage` metaclass and its payload/via facts lower below; owned members lower
    /// through the same `lower_action_def_body` as an `action def`'s body (BNF `ActionUsageBody`
    /// is a structurally near-identical production, differing only in the extra `VariantUsage`
    /// alternative, which is itself out of scope and so folds into the same unsupported family).
    pub(crate) fn lower_action_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserActionUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.name)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let is_accept_action = node.value.accept.is_some();
        let is_send_action = node.value.keyword == ActionUsageKeyword::Send;
        let (accept_has_payload_argument, accept_has_receiver_argument) = node
            .value
            .accept
            .as_ref()
            .map(|accept| match accept {
                TransitionAccept::Shorthand(_, via) => (true, via.is_some()),
                TransitionAccept::TimeTrigger(_, _)
                | TransitionAccept::NamedTimeTrigger(_, _, _) => (true, false),
                TransitionAccept::Payload(_, via) => (false, via.is_some()),
            })
            .map_or((None, None), |(payload, receiver)| {
                (Some(payload), Some(receiver))
            });
        let declaration = self.push_typed_declaration(
            document,
            owner,
            if is_accept_action {
                DeclarationKind::AcceptActionUsage
            } else if is_send_action {
                DeclarationKind::SendActionUsage
            } else {
                DeclarationKind::ActionUsage
            },
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    is_abstract: node.value.is_abstract,
                    variation: node.value.is_variation,
                    individual: node.value.is_individual,
                    reference: node.value.is_reference,
                    ordered: node.value.multiplicity_modifiers.is_ordered(),
                    nonunique: !node.value.multiplicity_modifiers.is_unique(),
                    // ActionUsage has no standalone `composite` token: its BNF's `ref action`
                    // branch is the non-composite alternative, so the parser's explicit
                    // reference fact is the authoritative source for the derived composite
                    // state needed by the normative `isComposite` predicates.
                    composite: !node.value.is_reference,
                    ..DeclarationModifiers::default()
                },
                multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                is_trigger_action: is_accept_action.then_some(false),
                accept_has_payload_argument,
                accept_has_receiver_argument,
                send_has_sender_argument: is_send_action.then_some(node.value.via.is_some()),
                send_has_receiver_argument: is_send_action.then_some(node.value.to.is_some()),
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
        // `ActionUsageDeclaration = UsageDeclaration ValuePart?`.
        if let Some(feature_value) = &node.value.value {
            self.record_feature_value(document, declaration, feature_value)?;
        }
        self.lower_accept_send_clauses(document, declaration, node)?;
        // An action usage is one of the two constructs whose body may not be written at all --
        // `action a accept M via v;` ends at the statement after it -- so an absent body is a
        // distinct upstream state from `;`, and neither owns members.
        match &node.value.body {
            Some(body) => self.lower_action_usage_body(document, declaration, body),
            None => Ok(()),
        }
    }

    /// Lowers the accept/send-suffix facts an `ActionUsage` may carry (BNF `AcceptParameterPart`/
    /// `SenderReceiverPart`, GH-86): a standalone control-node statement's typed `accept name :
    /// Type` payload (`ActionUsage.accept`), a `send`-suffixed usage's optional payload
    /// (`ActionUsage.send`, either a typed-name clause like `accept`'s or a general expression
    /// e.g. `send new Publish(...)`), and the optional trailing `via <port>`/`to <target>` clauses
    /// shared by both forms. Only the payload TYPE reference (`AcceptPayloadType`) and the via/to
    /// operand references (`AcceptVia`/`SendTarget`) are resolved; the payload's own declared NAME
    /// is not a reference target (mirrors `InOutDecl`'s own scope boundary -- the name introduces a
    /// binding, it does not reference one). Sourced directly at `declaration` (the `ActionUsage`'s
    /// own declaration), not an anonymous nested one: unlike `Bind`/`Allocate`, each `ActionUsage`
    /// already has its own unique declaration to source these facts at.
    pub(crate) fn lower_accept_send_clauses(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        node: &Node<ParserActionUsage>,
    ) -> Result<(), ConstructionError> {
        let family = UnsupportedFamily::ActionUsageMember;
        if let Some(accept) = &node.value.accept {
            let text = self.accept_text(document, accept);
            self.record_action_text(declaration, text);
            self.lower_accept_trigger(document, declaration, family, accept, node.span)?;
        }
        if let Some(send) = &node.value.send {
            let payload = match send {
                SendPayload::Typed(clause) => self.payload_clause_text(document, clause),
                SendPayload::Expression(expr) => self.guard_text(document, expr).into(),
            };
            let text = self.transfer_text(
                document,
                "send",
                &payload,
                node.value.via.as_ref(),
                node.value.to.as_ref(),
            );
            self.record_action_text(declaration, text);
            match send {
                SendPayload::Typed(clause) => {
                    self.lower_payload_clause_type(document, declaration, clause)?;
                }
                SendPayload::Expression(expr) => {
                    self.lower_constraint_expression(document, declaration, family, expr)?;
                }
            }
        }
        if let Some(via) = &node.value.via {
            self.lower_satisfy_operand(
                document,
                declaration,
                family,
                ReferenceKind::AcceptVia,
                via,
            )?;
        }
        if let Some(to) = &node.value.to {
            self.lower_satisfy_operand(
                document,
                declaration,
                family,
                ReferenceKind::SendTarget,
                to,
            )?;
        }
        Ok(())
    }

    /// Resolves a `PayloadClause`'s optional `: Type` suffix (`accept name : Type`/`send name :
    /// Type`) as an `AcceptPayloadType` reference, resolved through the same
    /// Subclassification/FeatureTyping `DeclarationDomain::Type` lexical lookup fixed point as
    /// `FeatureTyping` -- the payload names a type, exactly like an ordinary parameter's type
    /// annotation.
    pub(crate) fn lower_payload_clause_type(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        clause: &sysml_v2_parser::ast::PayloadClause,
    ) -> Result<(), ConstructionError> {
        self.lower_payload_type(document, declaration, clause.type_name)
    }

    pub(crate) fn lower_payload_type(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        type_name: Option<sysml_v2_parser::QualifiedReferenceId>,
    ) -> Result<(), ConstructionError> {
        let Some(type_name) = type_name else {
            return Ok(());
        };
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(type_name)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::AcceptPayloadType,
            document,
            local: type_name,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })?;
        Ok(())
    }

    /// Lowers the `ActionUsageBody` owned by an `action` usage (BNF `ActionUsageBodyElement`):
    /// see `lower_action_def_body` for the shared recognized/unsupported shape. The one
    /// additional alternative here, `VariantUsage`, wraps the same `ast::VariantUsage` node
    /// `lower_variant_usage` already lowers for `PartUsageBodyElement::VariantUsage`/
    /// `PerformBodyElement::Variant`, so it dispatches there rather than staying unconditionally
    /// unsupported. Delegates each element to `lower_action_usage_body_element`, which
    /// `PerformBodyElement::Action` (BNF `PerformBodyElement`, the identical body-element shape an
    /// anonymous `perform action { ... }` owns) also calls directly, since a `perform action`'s
    /// own body is typed `ActionUsageBodyElement` too, not a distinct enum.
    pub(crate) fn lower_action_usage_body(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        body: &ActionUsageBody,
    ) -> Result<(), ConstructionError> {
        let ActionUsageBody::Brace { elements, .. } = body else {
            return Ok(());
        };
        for element in elements {
            self.lower_action_usage_body_element(document, owner, element)?;
        }
        Ok(())
    }

    /// Lowers one `ActionUsageBodyElement` (see `lower_action_usage_body`'s doc comment for why
    /// this is a standalone per-element function rather than inlined into that loop).
    pub(crate) fn lower_action_usage_body_element(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        element: &Node<ActionUsageBodyElement>,
    ) -> Result<(), ConstructionError> {
        match &element.value {
            ActionUsageBodyElement::ExtendedDefinition(node) => {
                self.lower_extended_definition(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::Package(node) => {
                self.lower_package(document, Some(owner), node)?
            }
            ActionUsageBodyElement::LibraryPackage(node) => {
                self.lower_library_package(document, Some(owner), node)?
            }
            ActionUsageBodyElement::ExtendedUsage(node) => {
                self.lower_extended_usage(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::PartDef(node) => {
                self.lower_part_def(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::ItemDef(node) => {
                self.lower_item_def(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::ViewDef(node) => {
                self.lower_view_def(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::RenderingDef(node) => {
                self.lower_rendering_def(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::ViewpointDef(node) => {
                self.lower_viewpoint_def(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::CaseUsage(node) => {
                self.lower_case_usage(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::AnalysisCaseUsage(node) => {
                self.lower_analysis_case_usage(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::VerificationCaseUsage(node) => {
                self.lower_verification_case_usage(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::UseCaseUsage(node) => {
                self.lower_use_case_usage(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::Error(error) => {
                self.push_recovery(document, error.span);
            }
            ActionUsageBodyElement::Import(node) => {
                // New upstream member kind: kept visible as unsupported rather than dropped.
                self.push_unsupported(document, UnsupportedFamily::ActionUsageMember, node.span);
            }
            ActionUsageBodyElement::ActionUsage(action_usage) => {
                self.lower_action_usage(document, Some(owner), action_usage)?;
            }
            // An action usage body is the same `ActionBody` as a definition body, so it owns
            // `perform` members the same way (#256).
            ActionUsageBodyElement::Perform(perform) => {
                self.lower_perform(document, Some(owner), perform)?;
            }
            ActionUsageBodyElement::ItemUsage(item_usage) => {
                self.lower_item_usage(document, Some(owner), item_usage)?;
            }
            ActionUsageBodyElement::MetadataUsage(metadata_usage) => {
                self.lower_metadata_usage(document, Some(owner), metadata_usage)?;
            }
            ActionUsageBodyElement::StateUsage(state_usage) => {
                self.lower_state_usage(document, Some(owner), state_usage)?;
            }
            ActionUsageBodyElement::Transition(transition) => {
                self.lower_transition(document, owner, transition)?;
            }
            ActionUsageBodyElement::OccurrenceUsage(occurrence_usage) => {
                self.lower_occurrence_usage(document, Some(owner), occurrence_usage)?;
            }
            ActionUsageBodyElement::ViewUsage(view) => {
                self.lower_view_usage(document, Some(owner), view)?;
            }
            ActionUsageBodyElement::PartUsage(part_usage) => {
                self.lower_part_usage(document, Some(owner), part_usage)?;
            }
            ActionUsageBodyElement::GuardedSuccession(guarded) => {
                self.lower_guarded_succession(
                    document,
                    owner,
                    UnsupportedFamily::ActionUsageMember,
                    guarded,
                )?;
            }
            ActionUsageBodyElement::FirstStmt(first_stmt) => {
                self.lower_first_stmt(
                    document,
                    owner,
                    UnsupportedFamily::ActionUsageMember,
                    first_stmt,
                )?;
            }
            ActionUsageBodyElement::InOutDecl(param) => {
                self.lower_parameter_declaration(
                    document,
                    Some(owner),
                    UnsupportedFamily::ActionUsageMember,
                    param,
                )?;
            }
            ActionUsageBodyElement::Annotating(member) => {
                self.lower_annotating_member(
                    document,
                    Some(owner),
                    UnsupportedFamily::ActionUsageMember,
                    member,
                )?;
            }
            ActionUsageBodyElement::Bind(node) => {
                self.lower_bind(document, owner, UnsupportedFamily::ActionUsageMember, node)?;
            }
            ActionUsageBodyElement::AssertConstraint(node) => {
                self.lower_assert_constraint_member(document, owner, node)?
            }
            ActionUsageBodyElement::RefDecl(node) => {
                self.lower_ref_decl(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::MergeStmt(node) => self.lower_first_merge_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                DeclarationKind::Merge,
                node.span,
                node.value.declaration.as_ref(),
                &node.value.prefix,
                &node.value.body,
            )?,
            ActionUsageBodyElement::DecisionStmt(node) => self.lower_first_merge_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                DeclarationKind::Decide,
                node.span,
                node.value.declaration.as_ref(),
                &node.value.prefix,
                &node.value.body,
            )?,
            ActionUsageBodyElement::JoinStmt(node) => self.lower_first_merge_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                DeclarationKind::Join,
                node.span,
                node.value.declaration.as_ref(),
                &node.value.prefix,
                &node.value.body,
            )?,
            ActionUsageBodyElement::ForkStmt(node) => self.lower_first_merge_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                DeclarationKind::Fork,
                node.span,
                node.value.declaration.as_ref(),
                &node.value.prefix,
                &node.value.body,
            )?,
            ActionUsageBodyElement::ThenAction(node) => {
                self.lower_then_action(
                    document,
                    owner,
                    UnsupportedFamily::ActionUsageMember,
                    node,
                )?;
            }
            ActionUsageBodyElement::FlowUsage(node) => {
                self.lower_flow_usage(document, owner, node)?
            }
            ActionUsageBodyElement::TerminateStmt(node) => self.lower_terminate_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                node,
            )?,
            ActionUsageBodyElement::DefaultReferenceUsage(node) => {
                self.lower_default_reference_usage(
                    document,
                    Some(owner),
                    UnsupportedFamily::ActionUsageMember,
                    node,
                )?;
            }
            ActionUsageBodyElement::WhileStmt(node) => self.lower_while_or_loop_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                DeclarationKind::While,
                node.span,
                Some(&node.value.condition),
                &node.value.body,
                node.value.until.as_ref(),
                &node.value.prefix,
            )?,
            ActionUsageBodyElement::LoopStmt(node) => self.lower_while_or_loop_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                DeclarationKind::Loop,
                node.span,
                None,
                &node.value.body,
                node.value.until.as_ref(),
                &node.value.prefix,
            )?,
            ActionUsageBodyElement::IfStmt(node) => self.lower_if_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                node.span,
                &node.value,
            )?,
            ActionUsageBodyElement::Assign(node) => self.lower_assign_stmt(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                node.span,
                &node.value,
            )?,
            ActionUsageBodyElement::ForLoop(node) => self.lower_for_loop(
                document,
                owner,
                UnsupportedFamily::ActionUsageMember,
                node.span,
                &node.value,
            )?,
            ActionUsageBodyElement::VariantUsage(node) => {
                self.lower_variant_usage(
                    document,
                    owner,
                    UnsupportedFamily::ActionUsageMember,
                    node,
                )?;
            }
            ActionUsageBodyElement::AttributeUsage(node) => {
                self.lower_attribute_usage(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::CalcUsage(node) => {
                self.lower_calc_usage(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::ActionDef(node) => {
                self.lower_action_def(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::Dependency(node) => {
                self.lower_dependency(document, Some(owner), node)?;
            }
            ActionUsageBodyElement::MetadataKeywordUsage(_) => {
                self.push_unsupported(document, UnsupportedFamily::ActionUsageMember, element.span)
            }
        }
        Ok(())
    }

    /// Lowers a `first X then Y;` control-flow succession statement (BNF `FirstStmt`) found
    /// inside an action def/usage body as its own `DeclarationKind::Succession`
    /// feature owned by the enclosing action def/usage `owner` declaration, mirroring
    /// `lower_end_decl`'s nested-declaration shape: both ends are lowered as authored
    /// `Succession` references sourced at this new declaration (not at `owner`
    /// directly), so lexical lookup starts in `owner`'s own scope -- where `X`/`Y` are actually
    /// declared as sibling actions -- rather than `owner`'s enclosing scope. An authored
    /// `succession <name> : <type>` prefix supplies the declaration identity and FeatureTyping
    /// reference; the bare form remains anonymous. The `first` end is
    /// always lowered; the `then` end is `None` for the standalone initial-node marker
    /// `first start;` (§6 G13), which is left as-is (no reference to lower). Braced body content
    /// remains out of scope.
    pub(crate) fn lower_first_stmt(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<FirstStmt>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.succession_name)?;
        let short_name = self.intern_short_name(document, node.value.succession_short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::Succession,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                // The succession feature's own multiplicity (`succession [n] first ... then ...`).
                multiplicity: multiplicity_facts(node.value.succession_multiplicity.as_ref()),
                // The per-end `first [m]`/`then [n]` multiplicities belong to the connector ends,
                // which are lowered as references, so they are the succession's end facts.
                succession_end_multiplicities: SuccessionEndMultiplicities::authored(
                    multiplicity_record(node.value.first_multiplicity.as_ref()),
                    multiplicity_record(node.value.then_multiplicity.as_ref()),
                ),
                is_initial_node_marker: node.value.then.is_none(),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        if let Some(type_name) = node.value.succession_type {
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
        self.lower_succession_end(
            document,
            declaration,
            family,
            ReferenceKind::Succession,
            &node.value.first,
        )?;
        if let Some(then) = &node.value.then {
            self.lower_succession_end(
                document,
                declaration,
                family,
                ReferenceKind::Succession,
                then,
            )?;
        }
        Ok(())
    }

    /// Lowers an action-only `GuardedSuccession` body element (`('succession' UsageDeclaration)?
    /// 'first' <feature-chain> 'if' <guard> 'then' <connector-end>`), mirroring `lower_first_stmt`:
    /// an anonymous `DeclarationKind::Succession` feature owned by `owner`, whose `first` source
    /// and `then` target are lowered as `ReferenceKind::Succession` references (both are
    /// grammar-owned member productions upstream, so neither is an expression), and whose guard
    /// is lowered through the same constraint-expression dispatch a `Transition`'s guard uses.
    /// The optional `succession` declaration contributes the succession feature's own
    /// multiplicity; its own body is not lowered, matching `lower_first_stmt`.
    pub(crate) fn lower_guarded_succession(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<GuardedSuccession>,
    ) -> Result<(), ConstructionError> {
        let succession = node.value.succession.as_ref();
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::Succession,
            None,
            node.span,
            DeclarationFacts {
                multiplicity: multiplicity_facts(
                    succession.and_then(|decl| decl.declaration.value.multiplicity.as_ref()),
                ),
                // The `first` source of a guarded succession is a bare member reference with no
                // multiplicity slot; only the `then` target end can author one.
                // A `references` end owns its multiplicity on its own end feature instead.
                succession_end_multiplicities: SuccessionEndMultiplicities::authored(
                    None,
                    kerml_bare_end_multiplicity(&node.value.target),
                ),
                rare: Some(Box::new(crate::lower::facts::RareDeclarationFacts {
                    succession_guard: Some(SuccessionGuard::Condition(
                        self.guard_text(document, &node.value.guard),
                    )),
                    ..Default::default()
                })),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(node.value.first)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::Succession,
            document,
            local: node.value.first,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })?;
        self.mint_succession_guard(document, declaration, family, &node.value.guard)?;
        self.lower_kerml_connector_end(
            document,
            declaration,
            ReferenceKind::Succession,
            &node.value.target,
        )
    }

    /// Lowers one succession end (the `first` or `then` operand of a `FirstStmt`, or -- reused
    /// verbatim by `AssignTarget`/`Decide`/`Merge`/`Fork`/`Join` -- any other paired/single-operand
    /// control-flow reference): its path expression is a structured `Expression` (not a flattened
    /// string), so a simple/qualified name (`Expression::FeatureRef`) resolves as an authored
    /// reference through the same shared lexical lookup as `ConnectorEnd`. A dotted feature-chain
    /// path -- either nested `Expression::MemberAccess` nodes or a single `Expression::
    /// FeatureChainRef` (the shape the parser actually produces for a dotted path with no
    /// intervening non-name segments, e.g. `assign a.b := ...;`'s target, mirroring
    /// `lower_satisfy_operand`'s identical `MemberAccess`/`FeatureChainRef` pairing) -- resolves as
    /// a `MemberAccessOperand` reference through typed member-access lowering. The bare
    /// `start`/`done` pseudo-action markers parse as an
    /// ordinary `FeatureRef` that legitimately fails to resolve because no such declaration is
    /// synthesized; any other expression shape is left as an explicit unsupported-member
    /// diagnostic.
    pub(crate) fn lower_succession_end(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        kind: ReferenceKind,
        node: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        self.lower_succession_end_reference(document, owner, family, kind, node)?;
        Ok(())
    }

    /// [`Self::lower_succession_end`], returning the one reference it pushed for the end, if the
    /// end's shape is one it resolves.
    pub(crate) fn lower_succession_end_reference(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        kind: ReferenceKind,
        node: &Node<Expression>,
    ) -> Result<Option<AuthoredReferenceId>, ConstructionError> {
        Ok(match &node.value {
            Expression::FeatureRef(target) => {
                let span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(*target)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                Some(self.push_reference(PendingReference {
                    source: owner,
                    kind,
                    document,
                    local: *target,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?)
            }
            Expression::MemberAccess { .. } | Expression::FeatureChainRef(_) => {
                // A dotted succession end is still a succession endpoint. Keep its role so
                // event precedence consumes the same resolved feature path as a simple end.
                let reference = if kind == ReferenceKind::Succession {
                    self.push_member_access_expression_with_kind(owner, document, kind, node)?
                } else {
                    self.push_member_access_expression(owner, document, node)?
                };
                if reference.is_none() {
                    self.push_unsupported(document, family, node.span);
                }
                reference
            }
            _ => {
                self.push_unsupported(document, family, node.span);
                None
            }
        })
    }

    /// Lowers a `decide`/`merge`/`fork`/`join` control node (BNF `DecisionStmt`/`MergeStmt`/
    /// `ForkStmt`/`JoinStmt`, which all share the identical `<keyword> <expr> <FirstMergeBody>`
    /// shape) as its own anonymous nested-declaration feature owned by `owner`, mirroring
    /// `lower_first_stmt`'s `Succession` shape: the required operand expression is lowered as a
    /// `kind` reference through `lower_succession_end`'s exact `FeatureRef`/`MemberAccess`
    /// dispatch, and a braced body's members recurse through `lower_first_merge_body`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_first_merge_stmt(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        decl_kind: DeclarationKind,
        span: Span,
        control_declaration: Option<&Node<UsageDeclaration>>,
        prefix: &sysml_v2_parser::ast::ControlNodePrefix,
        body: &FirstMergeBody,
    ) -> Result<(), ConstructionError> {
        // `UsageDeclaration` is the node's own declaration, not a reference to another element:
        // `merge continue;` declares a MergeNode named `continue`, `merge;` declares an anonymous
        // one, and a short name, multiplicity or specialization (`fork f [*] :> g;`) is part of
        // the same declaration, as for every other usage.
        let usage = control_declaration.map(|node| &node.value);
        let name = match usage {
            Some(usage) => self.intern_declaration_name(document, usage.identification.name)?,
            None => None.into(),
        };
        let mut facts = DeclarationFacts {
            modifiers: control_node_prefix_modifiers(prefix),
            direction: direction_node_fact(prefix.ref_prefix.direction.as_ref()),
            portion_kind: portion_kind_node_fact(prefix.portion.as_ref()),
            ..DeclarationFacts::none()
        };
        if let Some(usage) = usage {
            facts.short_name = self.intern_short_name(document, usage.identification.short_name)?;
            facts.multiplicity = multiplicity_facts(usage.multiplicity.as_ref());
            facts.modifiers.ordered = usage.multiplicity_modifiers.is_ordered();
            facts.modifiers.nonunique = !usage.multiplicity_modifiers.is_unique();
        }
        let declaration =
            self.push_typed_declaration(document, Some(owner), decl_kind, name, span, facts)?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            span,
        )?;
        if let Some(usage) = usage {
            self.lower_usage_declaration_clauses(document, declaration, usage, false, None)?;
        }
        self.lower_usage_extension_keywords(document, declaration, &prefix.extension_keywords)?;
        self.lower_first_merge_body(document, declaration, family, body)
    }

    /// Lowers a `decide`/`merge`/`fork`/`join` node's optional braced body (BNF
    /// `FirstMergeBody::Brace`): each retained member is an ordinary `ActionDefBodyElement`, so
    /// the common nested shapes actually authored -- `in`/`out` parameter declarations (a fork's
    /// output flows, e.g. `fork F { in a; out b1; out b2; }`), nested action usages, and further
    /// `then <target>;` continuations -- recurse through the same lowering functions an ordinary
    /// action def/usage body uses. Anything else falls through to the existing
    /// unsupported-member diagnostic, unchanged in kind from prior behavior.
    pub(crate) fn lower_first_merge_body(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        body: &FirstMergeBody,
    ) -> Result<(), ConstructionError> {
        let FirstMergeBody::Brace { elements, .. } = body else {
            return Ok(());
        };
        for element in elements {
            match &element.value {
                FirstMergeBodyElement::Error(error) => {
                    self.push_recovery(document, error.span);
                }
                FirstMergeBodyElement::Unsupported(_) => {
                    self.push_unsupported(document, family, element.span);
                }
                FirstMergeBodyElement::Member(member) => match &member.value {
                    ActionDefBodyElement::ActionUsage(action_usage) => {
                        self.lower_action_usage(document, Some(owner), action_usage)?;
                    }
                    ActionDefBodyElement::InOutDecl(param) => {
                        self.lower_parameter_declaration(document, Some(owner), family, param)?;
                    }
                    ActionDefBodyElement::ThenAction(then_action) => {
                        self.lower_then_action(document, owner, family, then_action)?;
                    }
                    ActionDefBodyElement::Annotating(member) => {
                        self.lower_annotating_member(document, Some(owner), family, member)?;
                    }
                    ActionDefBodyElement::MergeStmt(node) => self.lower_first_merge_stmt(
                        document,
                        owner,
                        family,
                        DeclarationKind::Merge,
                        node.span,
                        node.value.declaration.as_ref(),
                        &node.value.prefix,
                        &node.value.body,
                    )?,
                    ActionDefBodyElement::DecisionStmt(node) => self.lower_first_merge_stmt(
                        document,
                        owner,
                        family,
                        DeclarationKind::Decide,
                        node.span,
                        node.value.declaration.as_ref(),
                        &node.value.prefix,
                        &node.value.body,
                    )?,
                    ActionDefBodyElement::JoinStmt(node) => self.lower_first_merge_stmt(
                        document,
                        owner,
                        family,
                        DeclarationKind::Join,
                        node.span,
                        node.value.declaration.as_ref(),
                        &node.value.prefix,
                        &node.value.body,
                    )?,
                    ActionDefBodyElement::ForkStmt(node) => self.lower_first_merge_stmt(
                        document,
                        owner,
                        family,
                        DeclarationKind::Fork,
                        node.span,
                        node.value.declaration.as_ref(),
                        &node.value.prefix,
                        &node.value.body,
                    )?,
                    _ => self.push_unsupported(document, family, element.span),
                },
            }
        }
        Ok(())
    }

    /// Lowers a `then <target>;` continuation statement (BNF `ThenAction`) found either as a
    /// direct action def/usage body element or nested inside a `decide`/`merge`/`fork`/`join`
    /// node's braced body: dispatches on `ThenTarget` to whichever existing lowering function
    /// already handles that target's own AST shape (an inline `action`/`perform` declaration, a
    /// nested `merge`/`fork`/`decide` control node, or a bare feature reference to an
    /// already-declared sibling node), so no new resolution machinery is written here. The
    /// `Accept` shorthand-trigger target is deliberately out of scope for this slice (mirroring
    /// `Transition`'s own `TransitionAccept::Payload`/`TimeTrigger` deferral) and falls through to
    /// the existing unsupported-member diagnostic.
    pub(crate) fn lower_then_action(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<ThenAction>,
    ) -> Result<(), ConstructionError> {
        self.lower_then_action_declared(document, owner, family, node)
            .map(|_| ())
    }

    /// Lowers a `then` and returns what it declared: the first member it added to its body,
    /// which is the continuation to a named feature or the node written after the keyword.
    fn lower_then_action_declared(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<ThenAction>,
    ) -> Result<Option<usize>, ConstructionError> {
        let first_new = self.declarations.len();
        let source = self.then_source(owner, first_new);
        self.lower_then_target(document, owner, family, node)?;
        let declared = (first_new..self.declarations.len())
            .find(|index| self.declarations[*index].owner == Some(owner));
        if let (Some(source), Some(declared)) = (source, declared) {
            self.declaration_facts[declared].then_source = Some(source);
        }
        Ok(declared)
    }

    /// Owns a succession guard as its own boolean expression, the same shape a transition guard
    /// uses, so the guard tree is that expression and not an operand of the enclosing action.
    fn mint_succession_guard(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        guard: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        let expression = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::KermlBooleanExpression,
            None,
            guard.span,
            DeclarationFacts {
                is_succession_guard: true,
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            expression,
            MembershipKind::Feature,
            Visibility::Default,
            guard.span,
        )?;
        self.push_evaluation_fact(
            expression,
            self.constraint_expression_site(document, &guard.value),
        );
        self.lower_constraint_expression(document, expression, family, guard)
    }

    /// The guard of a conditional succession as it is written, with its white space collapsed.
    pub(super) fn guard_text(&self, document: DocumentIdx, guard: &Node<Expression>) -> Box<str> {
        let source = self.documents[document.index()].parsed.source.as_str();
        source
            .get(guard.span.offset..guard.span.offset + guard.span.len)
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .into()
    }

    /// Records what an accept, send or assignment action does, for its notation.
    pub(super) fn record_action_text(&mut self, action: DeclarationId, text: String) {
        self.declaration_facts[action.index()]
            .rare_mut()
            .action_text = Some(text.into());
    }

    /// `accept <payload> (via <port>)?` as written.
    fn accept_text(&self, document: DocumentIdx, accept: &TransitionAccept) -> String {
        use sysml_v2_parser::ast::TriggerKind;
        let trigger = |kind: &TriggerKind, argument: &Node<Expression>| {
            let keyword = match kind {
                TriggerKind::When => "when",
                TriggerKind::At => "at",
                TriggerKind::After => "after",
            };
            format!("{keyword} {}", self.guard_text(document, argument))
        };
        let (payload, via) = match accept {
            TransitionAccept::Shorthand(payload, via) => {
                (self.guard_text(document, payload).into(), via.as_ref())
            }
            TransitionAccept::TimeTrigger(kind, argument) => (trigger(kind, argument), None),
            TransitionAccept::NamedTimeTrigger(name, kind, argument) => (
                format!(
                    "{} {}",
                    self.declared_name_text(document, *name),
                    trigger(kind, argument)
                ),
                None,
            ),
            TransitionAccept::Payload(clause, via) => {
                (self.payload_clause_text(document, clause), via.as_ref())
            }
        };
        self.transfer_text(document, "accept", &payload, via, None)
    }

    /// `<keyword> <payload> (via <port>)? (to <receiver>)?` as written.
    pub(super) fn transfer_text(
        &self,
        document: DocumentIdx,
        keyword: &str,
        payload: &str,
        via: Option<&Node<Expression>>,
        to: Option<&Node<Expression>>,
    ) -> String {
        let mut text = format!("{keyword} {payload}").trim_end().to_owned();
        for (keyword, operand) in [("via", via), ("to", to)] {
            if let Some(operand) = operand {
                text.push_str(&format!(
                    " {keyword} {}",
                    self.guard_text(document, operand)
                ));
            }
        }
        text
    }

    /// An accept or send payload written `payload (: Type)?`, whose first part is an expression.
    pub(super) fn typed_payload_text(
        &self,
        document: DocumentIdx,
        payload: &str,
        type_name: Option<sysml_v2_parser::QualifiedReferenceId>,
    ) -> String {
        let type_name = type_name.and_then(|type_name| {
            let parsed = &self.documents[document.index()].parsed;
            let span = parsed.qualified_reference(type_name)?.metadata.span;
            parsed
                .source
                .as_str()
                .get(span.offset..span.offset + span.len)
        });
        match type_name {
            Some(type_name) if payload.is_empty() => format!(": {type_name}"),
            Some(type_name) => format!("{payload} : {type_name}"),
            None => payload.to_owned(),
        }
    }

    fn payload_clause_text(
        &self,
        document: DocumentIdx,
        clause: &sysml_v2_parser::ast::PayloadClause,
    ) -> String {
        let name = self.declared_name_text(document, clause.name);
        self.typed_payload_text(document, &name, clause.type_name)
    }

    fn declared_name_text(
        &self,
        document: DocumentIdx,
        name: sysml_v2_parser::ast::DeclarationName,
    ) -> String {
        self.documents[document.index()]
            .parsed
            .decoded_declaration_name(name)
            .map(|name| name.to_string())
            .unwrap_or_default()
    }

    /// The target of a brace-less `then <feature>;` branch of an `if`, when the branch is one.
    fn conditional_succession_branch(body: &ActionBranchBody) -> Option<&Node<ThenAction>> {
        match body {
            ActionBranchBody::Shorthand(element) => match &element.value {
                ActionDefBodyElement::ThenAction(then)
                    if matches!(then.value.target, ThenTarget::Feature(_)) =>
                {
                    Some(then)
                }
                _ => None,
            },
            ActionBranchBody::Braced(_) => None,
        }
    }

    /// Lowers `if <guard> then <feature>; (else <feature>;)?` written without braces. An
    /// `IfNode` has a braced body (SysML 8.2.2.17.3), so this text is a `GuardedTargetSuccession`
    /// and a `DefaultTargetSuccession` (8.2.2.17.8): conditional successions in the `then`
    /// shorthand, from the same source as a plain `then` at this place. Returns `false` when
    /// `node` is not of that form.
    fn lower_conditional_target_successions(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &IfStmt,
    ) -> Result<bool, ConstructionError> {
        let Some(then) = Self::conditional_succession_branch(&node.then_body) else {
            return Ok(false);
        };
        let otherwise = match &node.else_body {
            None => None,
            Some(body) => match Self::conditional_succession_branch(body) {
                Some(otherwise) => Some(otherwise),
                None => return Ok(false),
            },
        };
        let guard = self.guard_text(document, &node.condition);
        if let Some(declared) = self.lower_then_action_declared(document, owner, family, then)? {
            self.declaration_facts[declared].rare_mut().succession_guard =
                Some(SuccessionGuard::Condition(guard));
            let declared =
                DeclarationId::from_index(declared).map_err(|_| ConstructionError::Capacity)?;
            self.mint_succession_guard(document, declared, family, &node.condition)?;
        } else {
            self.lower_constraint_expression(document, owner, family, &node.condition)?;
        }
        if let Some(otherwise) = otherwise {
            if let Some(declared) =
                self.lower_then_action_declared(document, owner, family, otherwise)?
            {
                self.declaration_facts[declared].rare_mut().succession_guard =
                    Some(SuccessionGuard::Else);
            }
        }
        Ok(true)
    }

    /// The source of a `then` about to be lowered into the body of `owner`, whose members so
    /// far are the declarations before `end`. See [`ThenSource`].
    pub(crate) fn then_source(&self, owner: DeclarationId, end: usize) -> Option<ThenSource> {
        use crate::model::element_kind::element_kind;
        use crate::ElementKind;
        for index in (owner.index() + 1..end).rev() {
            let declaration = &self.declarations[index];
            if declaration.owner != Some(owner) {
                continue;
            }
            let id = DeclarationId::from_index(index).ok()?;
            if self.declaration_facts[index].is_initial_node_marker {
                return Some(ThenSource::InitialNode(id));
            }
            // A conditional succession is a transition usage, which is an action usage; the
            // rule skips it like any other succession.
            if declaration.kind != DeclarationKind::Transition
                && element_kind(declaration.kind).conforms_to(ElementKind::OccurrenceUsage)
            {
                return Some(ThenSource::Declaration(id));
            }
        }
        // A `then` in the body of a control node continues from that node.
        matches!(
            self.declarations[owner.index()].kind,
            DeclarationKind::Decide
                | DeclarationKind::Merge
                | DeclarationKind::Fork
                | DeclarationKind::Join
        )
        .then_some(ThenSource::Declaration(owner))
    }

    fn lower_then_target(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<ThenAction>,
    ) -> Result<(), ConstructionError> {
        match &node.value.target {
            // `then action ...;` and `then send ... to ...;` are the same `ActionUsage` shape
            // upstream -- the send form is the one carrying `send`/`via`/`to` clauses, which
            // `lower_action_usage` already reads off the usage itself.
            ThenTarget::Action(action_usage) | ThenTarget::Send(action_usage) => {
                self.lower_action_usage(document, Some(owner), action_usage)?;
            }
            ThenTarget::Perform(perform) => {
                self.lower_perform(document, Some(owner), perform)?;
            }
            ThenTarget::Merge(merge_stmt) => self.lower_first_merge_stmt(
                document,
                owner,
                family,
                DeclarationKind::Merge,
                merge_stmt.span,
                merge_stmt.value.declaration.as_ref(),
                &merge_stmt.value.prefix,
                &merge_stmt.value.body,
            )?,
            ThenTarget::Fork(fork_stmt) => self.lower_first_merge_stmt(
                document,
                owner,
                family,
                DeclarationKind::Fork,
                fork_stmt.span,
                fork_stmt.value.declaration.as_ref(),
                &fork_stmt.value.prefix,
                &fork_stmt.value.body,
            )?,
            ThenTarget::Join(join_stmt) => self.lower_first_merge_stmt(
                document,
                owner,
                family,
                DeclarationKind::Join,
                join_stmt.span,
                join_stmt.value.declaration.as_ref(),
                &join_stmt.value.prefix,
                &join_stmt.value.body,
            )?,
            ThenTarget::Decide(decision_stmt) => self.lower_first_merge_stmt(
                document,
                owner,
                family,
                DeclarationKind::Decide,
                decision_stmt.span,
                decision_stmt.value.declaration.as_ref(),
                &decision_stmt.value.prefix,
                &decision_stmt.value.body,
            )?,
            // `then if <condition> { ... }` -- an inline conditional action node, lowered
            // through the same owner the standalone `if` body element uses.
            ThenTarget::If(if_stmt) => {
                self.lower_if_stmt(document, owner, family, if_stmt.span, &if_stmt.value)?
            }
            // `then while`, `then loop` and `then for` are the same nodes as the standalone
            // body elements.
            ThenTarget::While(stmt) => self.lower_while_or_loop_stmt(
                document,
                owner,
                family,
                DeclarationKind::While,
                stmt.span,
                Some(&stmt.value.condition),
                &stmt.value.body,
                stmt.value.until.as_ref(),
                &stmt.value.prefix,
            )?,
            ThenTarget::Loop(stmt) => self.lower_while_or_loop_stmt(
                document,
                owner,
                family,
                DeclarationKind::Loop,
                stmt.span,
                None,
                &stmt.value.body,
                stmt.value.until.as_ref(),
                &stmt.value.prefix,
            )?,
            ThenTarget::For(stmt) => {
                self.lower_for_loop(document, owner, family, stmt.span, &stmt.value)?
            }
            ThenTarget::Feature(expression) => {
                let declaration = self.push_typed_declaration(
                    document,
                    Some(owner),
                    DeclarationKind::ThenContinuation,
                    None,
                    node.span,
                    // A synthesized scope for the `then <feature>` continuation target.
                    DeclarationFacts::none(),
                )?;
                self.push_membership(
                    declaration,
                    MembershipKind::Feature,
                    Visibility::Default,
                    node.span,
                )?;
                self.lower_succession_end(
                    document,
                    declaration,
                    family,
                    ReferenceKind::ThenTarget,
                    expression,
                )?;
            }
            ThenTarget::Accept(accept) => {
                self.lower_then_accept(document, owner, family, accept)?;
            }
        }
        Ok(())
    }

    /// Lowers an `assign <target> := <value>;` reassignment statement (BNF `AssignStmt`, `ast::
    /// AssignStmt`; a `then assign ...;` also carries the source of its succession, like any other
    /// `then` node) as its own anonymous `DeclarationKind::Assign` feature
    /// owned by `owner`, mirroring `lower_bind`'s "statement, not a new named usage" shape: `lhs`
    /// is lowered as an `AssignTarget` reference through the exact `lower_succession_end` `FeatureRef`/
    /// `MemberAccess` dispatch every other paired/single-operand control-flow reference kind uses,
    /// and `rhs` is lowered through the shared value-assignment pipeline (`classify_constraint_
    /// expression`/`lower_constraint_expression`), publishing its own evaluation fact exactly like
    /// an attribute default value.
    pub(crate) fn lower_assign_stmt(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        span: Span,
        node: &AssignStmt,
    ) -> Result<(), ConstructionError> {
        // `then assign` is SysML's `SourceSuccessionMember ActionNodeMember` (8.2.2.17.1): a
        // succession from the preceding member to this assignment node.
        let then_source = node
            .is_then
            .then(|| self.then_source(owner, self.declarations.len()))
            .flatten();
        // `AssignmentNodeDeclaration = ActionNodeUsageDeclaration? 'assign' ...`: a named
        // `action inc assign x := 1;` is one assignment node called `inc`.
        let declaration = self.lower_structured_action_declaration(
            document,
            owner,
            DeclarationKind::Assign,
            span,
            &node.prefix,
        )?;
        self.declaration_facts[declaration.index()].then_source = then_source;
        self.lower_assignment_operands(document, declaration, family, &node.lhs, &node.rhs)
    }

    pub(crate) fn lower_assignment_operands(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        family: UnsupportedFamily,
        lhs: &Node<Expression>,
        rhs: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        let text = format!(
            "assign {} := {}",
            self.guard_text(document, lhs),
            self.guard_text(document, rhs)
        );
        self.record_action_text(declaration, text);
        let referent = self.lower_succession_end_reference(
            document,
            declaration,
            family,
            ReferenceKind::AssignTarget,
            lhs,
        )?;
        // The target parameter and the two Features it owns (`TargetParameter`/`TargetFeature`/
        // `TargetAccessedFeatureMember`), each spanning the authored target.
        let target_parameter = self.push_typed_declaration(
            document,
            Some(declaration),
            DeclarationKind::ParameterUsage,
            None,
            lhs.span,
            DeclarationFacts {
                direction: Some(ParameterDirection::In),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            target_parameter,
            MembershipKind::Feature,
            Visibility::Default,
            lhs.span,
        )?;
        let starting_at = self.push_typed_declaration(
            document,
            Some(target_parameter),
            DeclarationKind::KermlFeature,
            None,
            lhs.span,
            DeclarationFacts::none(),
        )?;
        self.push_membership(
            starting_at,
            MembershipKind::Feature,
            Visibility::Default,
            lhs.span,
        )?;
        let accessed_feature = self.push_typed_declaration(
            document,
            Some(starting_at),
            DeclarationKind::ReferenceUsage,
            None,
            lhs.span,
            DeclarationFacts::none(),
        )?;
        self.push_membership(
            accessed_feature,
            MembershipKind::Feature,
            Visibility::Default,
            lhs.span,
        )?;
        self.assignments
            .push(crate::lower::facts::AssignmentRecord {
                assignment: declaration,
                target_parameter,
                starting_at,
                accessed_feature,
                referent,
            });
        self.push_evaluation_fact(
            declaration,
            self.constraint_expression_site(document, &rhs.value),
        );
        self.lower_constraint_expression(document, declaration, family, rhs)
    }

    /// Preserve the shared ActionNodePrefix on for/while/loop declarations, and record the node's
    /// own feature membership.
    fn lower_structured_action_declaration(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        kind: DeclarationKind,
        span: Span,
        prefix: &sysml_v2_parser::ast::ActionNodePrefix,
    ) -> Result<DeclarationId, ConstructionError> {
        use crate::lower::facts::{occurrence_prefix_direction, occurrence_prefix_modifiers};
        let usage = prefix
            .action_declaration
            .as_ref()
            .and_then(|node| node.declaration.as_ref());
        let name = match usage {
            Some(usage) => self.intern_declaration_name(document, usage.identification.name)?,
            None => None.into(),
        };
        let mut facts = DeclarationFacts {
            modifiers: occurrence_prefix_modifiers(&prefix.occurrence_prefix),
            direction: occurrence_prefix_direction(&prefix.occurrence_prefix),
            portion_kind: portion_kind_node_fact(prefix.occurrence_prefix.portion()),
            ..DeclarationFacts::none()
        };
        if let Some(usage) = usage {
            facts.short_name = self.intern_short_name(document, usage.identification.short_name)?;
            facts.multiplicity = multiplicity_facts(usage.multiplicity.as_ref());
            facts.modifiers.ordered = usage.multiplicity_modifiers.is_ordered();
            facts.modifiers.nonunique = !usage.multiplicity_modifiers.is_unique();
        }
        let declaration =
            self.push_typed_declaration(document, Some(owner), kind, name, span, facts)?;
        // The node's own membership precedes its clauses and annotations, as for every usage.
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            span,
        )?;
        if let Some(usage) = usage {
            self.lower_usage_declaration_clauses(document, declaration, usage, false, None)?;
        }
        self.lower_usage_extension_keywords(
            document,
            declaration,
            &prefix.occurrence_prefix.extension_keywords,
        )?;
        Ok(declaration)
    }

    /// Lowers a `while <condition> { ... }` (BNF `WhileStmt`) or bare `loop { ... }` (BNF
    /// `LoopStmt`, no condition) control node as its own nested-declaration feature
    /// owned by `owner`, mirroring `lower_first_merge_stmt`'s shape: an optional boolean
    /// `condition` is lowered through the same `classify_expression`/
    /// `lower_constraint_expression` machinery already used for `decide`'s branch guards/
    /// transition guards/filter conditions (a loop condition is a genuine boolean expression, not
    /// a control-node reference, unlike `decide`/`merge`/`fork`/`join`'s own operand), and the
    /// body's nested statements recurse through `lower_action_def_body` -- the same dispatch this
    /// helper is itself reached from, since a nested body is always typed `ActionDefBody`
    /// regardless of whether the enclosing action is a def or a usage.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_while_or_loop_stmt(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        decl_kind: DeclarationKind,
        span: Span,
        condition: Option<&Node<Expression>>,
        body: &ActionBodyParameter,
        until: Option<&sysml_v2_parser::ast::UntilParameter>,
        prefix: &sysml_v2_parser::ast::ActionNodePrefix,
    ) -> Result<(), ConstructionError> {
        let declaration =
            self.lower_structured_action_declaration(document, owner, decl_kind, span, prefix)?;
        if let Some(condition) = condition {
            self.push_evaluation_fact(
                declaration,
                self.constraint_expression_site(document, &condition.value),
            );
            self.lower_constraint_expression(document, declaration, family, condition)?;
        }
        self.lower_loop_body(document, declaration, body)?;
        if let Some(until) = until {
            // The optional third input is a distinct expression. Do not replace the while
            // condition or evaluate it at construction time as if it were the loop's result.
            let (parameter, _) = self.mint_value_expression(
                document,
                declaration,
                Some(crate::MembershipRole::Parameter),
                &until.expression,
            )?;
            self.declaration_facts[parameter.index()].direction = Some(ParameterDirection::In);
            self.declaration_facts[parameter.index()]
                .rare_mut()
                .action_input_parameter_position = Some(3);
            self.push_evaluation_fact(
                parameter,
                self.constraint_expression_site(document, &until.expression.value),
            );
            self.lower_constraint_expression(document, parameter, family, &until.expression)?;
        }
        Ok(())
    }

    /// Lowers an `if <condition> { ... } (else { ... })?` control node (BNF `IfStmt`) as its own
    /// anonymous nested-declaration feature owned by `owner`, same condition handling as
    /// `lower_while_or_loop_stmt`. Both `then_body` and `else_body` (when present) recurse through
    /// `lower_action_def_body`, owned by this one `If` declaration -- branch bodies are not
    /// distinguished from one another as separate declaration scopes, mirroring how `decide`'s own
    /// braced body is a single undifferentiated scope.
    pub(crate) fn lower_if_stmt(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        span: Span,
        node: &IfStmt,
    ) -> Result<(), ConstructionError> {
        if self.lower_conditional_target_successions(document, owner, family, node)? {
            return Ok(());
        }
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::If,
            None,
            span,
            DeclarationFacts {
                has_else_action: Some(node.else_body.is_some()),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            span,
        )?;
        self.push_evaluation_fact(
            declaration,
            self.constraint_expression_site(document, &node.condition.value),
        );
        self.lower_constraint_expression(document, declaration, family, &node.condition)?;
        let then_start = self.declarations.len();
        self.lower_action_branch_body(document, declaration, &node.then_body)?;
        self.mark_single_action_input_parameter(declaration, then_start, 2);
        if let Some(else_body) = &node.else_body {
            let else_start = self.declarations.len();
            self.lower_action_branch_body(document, declaration, else_body)?;
            self.mark_single_action_input_parameter(declaration, else_start, 3);
        }
        Ok(())
    }

    /// Marks the sole direct ActionUsage produced by one control branch/body as its canonical
    /// input parameter. A branch with zero or multiple direct actions remains unmarked instead of
    /// silently selecting one by traversal order.
    fn mark_single_action_input_parameter(
        &mut self,
        owner: DeclarationId,
        declaration_start: usize,
        position: u32,
    ) {
        let mut candidates = self
            .declarations
            .iter()
            .enumerate()
            .skip(declaration_start)
            .filter(|(_, declaration)| {
                declaration.owner == Some(owner) && declaration.kind.is_action_usage()
            })
            .map(|(index, _)| index);
        let Some(candidate) = candidates.next() else {
            return;
        };
        if candidates.next().is_some() {
            return;
        }
        if let Some(facts) = self.declaration_facts.get_mut(candidate) {
            facts.rare_mut().action_input_parameter_position = Some(position);
        }
    }

    /// Lowers one branch of an `if` control node (`ast::ActionBranchBody`). The grammar offers two
    /// spellings -- a braced action body, or a single member written without braces (`if x then
    /// y;`) -- which are different authored syntax and so different states upstream. They own the
    /// same members either way, so both dispatch through the same walker; the branch keeps no
    /// declaration scope of its own (see `lower_if_stmt`).
    pub(crate) fn lower_action_branch_body(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        body: &ActionBranchBody,
    ) -> Result<(), ConstructionError> {
        match body {
            ActionBranchBody::Braced(body) => self.lower_action_def_body(document, owner, body),
            ActionBranchBody::Shorthand(element) => {
                self.lower_action_def_body_element(document, owner, element)
            }
        }
    }

    /// Lower a for-loop's node declaration, sequence expression, variable UsageDeclaration and
    /// body. The variable belongs to the loop's lexical scope and retains its authored type,
    /// multiplicity and specialization clauses. This does not execute the loop or infer the
    /// variable's type from the sequence expression.
    pub(crate) fn lower_for_loop(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        span: Span,
        node: &ForLoop,
    ) -> Result<(), ConstructionError> {
        let declaration = self.lower_structured_action_declaration(
            document,
            owner,
            DeclarationKind::ForLoop,
            span,
            &node.prefix,
        )?;
        self.push_evaluation_fact(
            declaration,
            self.constraint_expression_site(document, &node.in_parameter.expression.value),
        );
        self.lower_constraint_expression(
            document,
            declaration,
            family,
            &node.in_parameter.expression,
        )?;
        let var_name =
            self.intern_declaration_name(document, node.variable.value.identification.name)?;
        let short_name =
            self.intern_short_name(document, node.variable.value.identification.short_name)?;
        let var_declaration = self.push_typed_declaration(
            document,
            Some(declaration),
            DeclarationKind::ForLoopVariable,
            var_name,
            node.variable.span,
            DeclarationFacts {
                short_name,
                multiplicity: multiplicity_facts(node.variable.value.multiplicity.as_ref()),
                modifiers: DeclarationModifiers {
                    ordered: node.variable.value.multiplicity_modifiers.is_ordered(),
                    nonunique: !node.variable.value.multiplicity_modifiers.is_unique(),
                    ..DeclarationModifiers::default()
                },
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            var_declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.variable.span,
        )?;
        self.lower_usage_declaration_clauses(
            document,
            var_declaration,
            &node.variable.value,
            false,
            None,
        )?;
        self.lower_loop_body(document, declaration, &node.body)
    }

    fn lower_loop_body(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        body: &ActionBodyParameter,
    ) -> Result<(), ConstructionError> {
        let Some(action) = &body.action_declaration else {
            let body_start = self.declarations.len();
            self.lower_action_def_body(document, owner, &body.body)?;
            self.mark_single_action_input_parameter(owner, body_start, 2);
            return Ok(());
        };
        let usage = action.value.declaration.as_ref();
        let name = self
            .intern_declaration_name(document, usage.and_then(|usage| usage.identification.name))?;
        let short_name = self.intern_short_name(
            document,
            usage.and_then(|usage| usage.identification.short_name),
        )?;
        let span = match &body.body {
            ActionDefBody::Brace { close, .. } => action.span.covering(close.span()),
            ActionDefBody::Semicolon { .. } => action.span,
        };
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::ActionUsage,
            name,
            span,
            DeclarationFacts {
                short_name,
                direction: Some(ParameterDirection::In),
                multiplicity: multiplicity_facts(
                    usage.and_then(|usage| usage.multiplicity.as_ref()),
                ),
                modifiers: DeclarationModifiers {
                    ordered: usage.is_some_and(|usage| usage.multiplicity_modifiers.is_ordered()),
                    nonunique: usage.is_some_and(|usage| !usage.multiplicity_modifiers.is_unique()),
                    ..DeclarationModifiers::default()
                },
                rare: Some(Box::new(crate::lower::facts::RareDeclarationFacts {
                    action_input_parameter_position: Some(2),
                    ..Default::default()
                })),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_role_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            crate::MembershipRole::Parameter,
            action.span,
        )?;
        if let Some(usage) = usage {
            self.lower_usage_declaration_clauses(document, declaration, usage, false, None)?;
        }
        self.lower_action_def_body(document, declaration, &body.body)
    }

    /// Lowers a `then accept ...;` (BNF `ThenTarget::Accept`, `ast::TransitionAccept`) as the
    /// anonymous accept action it declares, with the trigger lowered at that action exactly as
    /// for a named `action a accept ...;` (see `lower_accept_trigger`). Names in the trigger are
    /// still found in the enclosing action's scope, which a member's lookup reaches.
    pub(crate) fn lower_then_accept(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        accept: &Node<TransitionAccept>,
    ) -> Result<(), ConstructionError> {
        // `then accept ...;` is the `then` shorthand before an accept action node (BNF
        // `AcceptNode`), like `then action a;` before an action. The node is anonymous: the
        // name after `accept` is that of its payload parameter, not of the action.
        let (has_payload_argument, has_receiver_argument) = match &accept.value {
            TransitionAccept::Shorthand(_, via) => (true, via.is_some()),
            TransitionAccept::TimeTrigger(_, _) | TransitionAccept::NamedTimeTrigger(_, _, _) => {
                (true, false)
            }
            TransitionAccept::Payload(_, via) => (false, via.is_some()),
        };
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::AcceptActionUsage,
            None,
            accept.span,
            DeclarationFacts {
                modifiers: DeclarationModifiers {
                    composite: true,
                    ..DeclarationModifiers::default()
                },
                is_trigger_action: Some(false),
                accept_has_payload_argument: Some(has_payload_argument),
                accept_has_receiver_argument: Some(has_receiver_argument),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            accept.span,
        )?;
        let text = self.accept_text(document, &accept.value);
        self.record_action_text(declaration, text);
        self.lower_accept_trigger(document, declaration, family, &accept.value, accept.span)
    }

    /// Lowers an `accept when|at|after <argument>` trigger as its own SysML
    /// `TriggerInvocationExpression` element owned by `owner` (the accept action, or the site an
    /// accept trigger is written at), spanning `span`, with its `TriggerKind`. The argument is
    /// lowered through the general constraint-expression dispatch at that element, and its
    /// syntax is recorded as far as it settles the argument's result type: a literal, or the
    /// feature reference whose settled feature carries the type.
    pub(crate) fn lower_trigger_invocation(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        kind: sysml_v2_parser::ast::TriggerKind,
        argument: &Node<Expression>,
        span: Span,
    ) -> Result<(), ConstructionError> {
        use crate::lower::facts::LiteralKind;
        use crate::lower::facts::TriggerArgument;
        use crate::lower::facts::TriggerInvocationKind;
        let expression = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::KermlExpression,
            None,
            span,
            DeclarationFacts::none(),
        )?;
        self.push_membership(
            expression,
            MembershipKind::Owning,
            Visibility::Default,
            span,
        )?;
        let result = self.push_typed_declaration(
            document,
            Some(expression),
            DeclarationKind::KermlFeature,
            None,
            span,
            DeclarationFacts {
                direction: Some(ParameterDirection::Out),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(result, MembershipKind::Feature, Visibility::Default, span)?;
        self.declaration_facts[expression.index()].expression_result = Some(result);
        self.push_evaluation_fact(
            expression,
            self.constraint_expression_site(document, &argument.value),
        );
        let argument_fact = match &argument.value {
            Expression::LiteralBoolean(_) => TriggerArgument::Literal(LiteralKind::Boolean),
            Expression::LiteralInteger(_) => TriggerArgument::Literal(LiteralKind::Integer),
            Expression::LiteralReal(_) => TriggerArgument::Literal(LiteralKind::Real),
            Expression::LiteralString(_) => TriggerArgument::Literal(LiteralKind::String),
            Expression::Null => TriggerArgument::Literal(LiteralKind::Null),
            Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => {
                self.note_expression_node(expression, argument);
                TriggerArgument::FeatureReference(self.push_expression_operand_reference_id(
                    document,
                    expression,
                    *target,
                    crate::lower::facts::ExpressionOperandRole::FeatureReference,
                )?)
            }
            _ => TriggerArgument::Other,
        };
        if let TriggerArgument::Literal(_) = argument_fact {
            self.lower_leaf_expression(document, expression, argument)?;
        }
        if argument_fact == TriggerArgument::Other {
            self.lower_constraint_expression(document, expression, family, argument)?;
        }
        self.declaration_facts[expression.index()]
            .rare_mut()
            .trigger_argument_text = Some(self.guard_text(document, argument));
        self.declaration_facts[expression.index()].trigger_kind = Some(match kind {
            sysml_v2_parser::ast::TriggerKind::When => TriggerInvocationKind::When,
            sysml_v2_parser::ast::TriggerKind::At => TriggerInvocationKind::At,
            sysml_v2_parser::ast::TriggerKind::After => TriggerInvocationKind::After,
        });
        self.trigger_invocations
            .push(crate::lower::facts::TriggerInvocationRecord {
                expression,
                argument: argument_fact,
            });
        Ok(())
    }

    /// The `TransitionAccept` dispatch shared by `then accept ...;` (see `lower_then_accept`) and
    /// an `ActionUsage`'s own `accept` clause, which upstream now types as the same production so
    /// the pin-valid `accept Type via port` shorthand and its `via` target are retained.
    pub(crate) fn lower_accept_trigger(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        accept: &TransitionAccept,
        span: Span,
    ) -> Result<(), ConstructionError> {
        match accept {
            TransitionAccept::Shorthand(expr, via) => {
                self.lower_accept_payload_expression(document, owner, family, expr)?;
                if let Some(via) = via {
                    self.lower_satisfy_operand(
                        document,
                        owner,
                        family,
                        ReferenceKind::AcceptVia,
                        via,
                    )?;
                }
            }
            TransitionAccept::TimeTrigger(kind, expr)
            | TransitionAccept::NamedTimeTrigger(_, kind, expr) => {
                self.lower_trigger_invocation(document, owner, family, *kind, expr, span)?;
            }
            TransitionAccept::Payload(clause, via) => {
                self.lower_payload_clause_type(document, owner, clause)?;
                if let Some(via) = via {
                    self.lower_satisfy_operand(
                        document,
                        owner,
                        family,
                        ReferenceKind::AcceptVia,
                        via,
                    )?;
                }
            }
        }
        Ok(())
    }

    /// The shorthand accept payload is a typing expression on every action surface.
    pub(crate) fn lower_accept_payload_expression(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        expr: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        // `accept T` names the payload's type (SysML `PayloadFeature`'s
        // `OwnedFeatureTyping`), not a feature reference.
        match &expr.value {
            Expression::FeatureRef(target) | Expression::FeatureChainRef(target) => {
                self.push_expression_operand_reference(
                    document,
                    owner,
                    *target,
                    crate::lower::facts::ExpressionOperandRole::PayloadTyping,
                )?;
            }
            _ => self.lower_constraint_expression(document, owner, family, expr)?,
        }
        Ok(())
    }

    /// Lowers a standalone, unnamed `flow (of <payload>)? <source> to <target>;` body element
    /// (BNF `FlowUsage`'s bare from/to shorthand, `ast::FlowUsage`) found inside an action
    /// def/usage body. Mirrors `lower_allocate`/`lower_bind`: an anonymous `DeclarationKind::Flow`
    /// feature owned by `owner`, with `from`/`to` lowered as authored `FlowSource`/`FlowTarget`
    /// references through `lower_kerml_connector_end` -- upstream types both ends as
    /// `KermlConnectorEnd`, the same connector-end shape the KerML connector, binding and
    /// succession members carry, so each end's `target` resolves through the shared
    /// `DeclarationDomain::Any` lexical lookup directly -- and the optional `of
    /// <payload>` clause's type resolved as a `FlowPayloadType` reference (mirroring
    /// `AcceptPayloadType`). A `: Type` clause on the flow itself (`type_name`) is a structurally
    /// distinct declaration form and stays unsupported, as does a *named* flow
    /// (`node.value.name.is_some()`, e.g. `flow generateToAmplify from a to b;`). The upstream
    /// misparse that made a name untrustworthy -- the canonical `flow from <a> to <b>;` shorthand
    /// consuming its own `from` keyword as the declared name -- is fixed, so an authored name is
    /// now a real one; lowering the named form is pending (planning/UPSTREAM_PARSER_GAPS.md,
    /// "Typed upstream, not yet lowered here").
    pub(crate) fn lower_flow_usage(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<FlowUsage>,
    ) -> Result<(), ConstructionError> {
        // Upstream now models `FlowDeclaration`'s two grammar alternatives: the endpoint-only
        // shorthand this lowering supports, and the declaration-led form, whose named/typed
        // shapes stay unsupported exactly as before.
        // `FlowDeclaration`'s two grammar alternatives: the endpoint-only shorthand, and the
        // declaration-led form (`flow f : T from a to b;`, `abstract flow flows : Flow[0..*]
        // nonunique :> messages { ... }`), whose `UsageDeclaration` clauses lower through the
        // same helpers every keyworded usage uses and whose endpoints are optional.
        let (usage, value, payloads, endpoints) = match &node.value.declaration {
            FlowDeclaration::EndpointOnly { endpoints } => (None, None, &[][..], Some(endpoints)),
            FlowDeclaration::Declared {
                declaration,
                value,
                payloads,
                endpoints,
                ..
            } => (
                Some(&declaration.value),
                value.as_ref(),
                payloads.as_slice(),
                endpoints.as_ref().as_ref(),
            ),
        };
        let name = self
            .intern_declaration_name(document, usage.and_then(|usage| usage.identification.name))?;
        let short_name = self.intern_short_name(
            document,
            usage.and_then(|usage| usage.identification.short_name),
        )?;
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            match node.value.kind {
                FlowUsageKind::Flow | FlowUsageKind::Message => DeclarationKind::Flow,
                FlowUsageKind::SuccessionFlow => DeclarationKind::SuccessionFlow,
            },
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    ordered: usage.is_some_and(|usage| usage.multiplicity_modifiers.is_ordered()),
                    nonunique: usage.is_some_and(|usage| !usage.multiplicity_modifiers.is_unique()),
                    ..DeclarationModifiers::default()
                },
                multiplicity: multiplicity_facts(
                    usage.and_then(|usage| usage.multiplicity.as_ref()),
                ),
                // KerML's `ownedEndFeatures` are the two typed `from`/`to` endpoints; a declared
                // flow without them owns no end features of its own.
                owned_end_feature_count: endpoints.map(|_| 2),
                rare: Some(Box::new(crate::lower::facts::RareDeclarationFacts {
                    payload_feature_count: Some(
                        u32::try_from(payloads.len()).map_err(|_| ConstructionError::Capacity)?,
                    ),
                    ..Default::default()
                })),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        if let Some(usage) = usage {
            self.lower_usage_declaration_clauses(document, declaration, usage, false, None)?;
        }
        if let Some(feature_value) = value {
            self.record_feature_value(document, declaration, feature_value)?;
        }
        for payload in payloads {
            if let Some(type_name) = payload.value.feature.value.type_name {
                let span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(type_name)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                self.push_reference(PendingReference {
                    source: declaration,
                    kind: ReferenceKind::FlowPayloadType,
                    document,
                    local: type_name,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?;
            }
        }
        if let Some(endpoints) = endpoints {
            self.lower_kerml_connector_end(
                document,
                declaration,
                ReferenceKind::FlowSource,
                &endpoints.from,
            )?;
            self.lower_kerml_connector_end(
                document,
                declaration,
                ReferenceKind::FlowTarget,
                &endpoints.to,
            )?;
        }
        self.lower_definition_body(document, declaration, &node.value.body)
    }

    /// Lowers a SysML `succession` usage (BNF `SuccessionUsage`: `'succession' UsageDeclaration?
    /// 'first' ConnectorEndMember 'then' ConnectorEndMember UsageBody`) found in a connection,
    /// occurrence, state, requirement or part-usage body, mirroring the KerML
    /// `lower_kerml_succession_member`: an optionally named `Succession` declaration whose two
    /// ends resolve as `Succession` references through `lower_succession_end` (a plain name or a
    /// dotted chain), an optional `: Type` typing, and its body members through the shared
    /// part-usage body dispatcher.
    pub(crate) fn lower_succession_usage(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<SuccessionUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_short_name(document, node.value.name)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::Succession,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                succession_end_multiplicities: SuccessionEndMultiplicities::authored(
                    multiplicity_record(node.value.source_multiplicity.as_ref()),
                    multiplicity_record(node.value.target_multiplicity.as_ref()),
                ),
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
        self.lower_succession_end(
            document,
            declaration,
            family,
            ReferenceKind::Succession,
            &node.value.source,
        )?;
        self.lower_succession_end(
            document,
            declaration,
            family,
            ReferenceKind::Succession,
            &node.value.target,
        )?;
        for element in node.value.body.members() {
            self.lower_part_usage_body_element(document, declaration, family, element)?;
        }
        Ok(())
    }

    /// Lowers a `terminate <target>;`/bare `terminate;` body element (BNF `TerminateStmt`, `ast::
    /// TerminateStmt`), named or not and optionally after `then`, found inside an action def/usage
    /// body. The optional `target` is resolved as
    /// a `TerminateTarget` reference through the shared `lower_satisfy_operand`
    /// `DeclarationDomain::Any` lexical lookup. The statement owns a distinct anonymous
    /// `TerminateActionUsage` identity; lexical resolution from that child still reaches sibling
    /// declarations through its owner. A bare `terminate;` has an implicit self argument and no
    /// authored reference, but retains the same action identity and argument position.
    pub(crate) fn lower_terminate_stmt(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<TerminateStmt>,
    ) -> Result<(), ConstructionError> {
        // `then terminate` is a succession from the preceding member to this node, as for every
        // `then` node (SysML 8.2.2.17.1).
        let then_source = node
            .value
            .is_then
            .then(|| self.then_source(owner, self.declarations.len()))
            .flatten();
        // `TerminateNode = OccurrenceUsagePrefix ActionNodeUsageDeclaration? 'terminate' ...`: a
        // named `action stop terminate;` is one terminate node called `stop`.
        let declaration = self.lower_structured_action_declaration(
            document,
            owner,
            DeclarationKind::TerminateActionUsage,
            node.span,
            &node.value.prefix,
        )?;
        self.declaration_facts[declaration.index()].then_source = then_source;
        if let Some(target) = &node.value.target {
            self.lower_satisfy_operand(
                document,
                declaration,
                family,
                ReferenceKind::TerminateTarget,
                target,
            )?;
        }
        Ok(())
    }

    /// Lowers an explicit `perform action <name> : <Type>;` performance usage (BNF `Perform`)
    /// found in a part def/usage or action def/usage body, mirroring `lower_action_usage`'s
    /// shape: ownership, membership, an optional `FeatureTyping`/`Subclassification` reference to
    /// the performed action type, and `subsets`/`redefines` specialization. Only nested `part`/
    /// `item` usages inside the perform's own body are lowered; the shorthand `perform <path>;`
    /// reference form (no declaration label) and other body content are out of scope.
    pub(crate) fn lower_perform(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserPerform>,
    ) -> Result<(), ConstructionError> {
        let declared = match &node.value.target {
            PerformActionTarget::Action(declaration) => Some(declaration.as_ref()),
            PerformActionTarget::Reference { specialization, .. } => specialization.as_deref(),
        };
        let name = self.intern_declaration_name(
            document,
            declared.and_then(|node| node.value.identification.name),
        )?;
        let short_name = self.intern_short_name(
            document,
            declared.and_then(|node| node.value.identification.short_name),
        )?;
        let (is_abstract, variation) =
            definition_prefix_modifiers(node.value.usage_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::PerformActionUsage,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    is_abstract,
                    variation,
                    ordered: declared
                        .is_some_and(|node| node.value.multiplicity_modifiers.is_ordered()),
                    nonunique: declared
                        .is_some_and(|node| !node.value.multiplicity_modifiers.is_unique()),
                    ..DeclarationModifiers::default()
                },
                multiplicity: multiplicity_facts(
                    declared.and_then(|decl| decl.value.multiplicity.as_ref()),
                ),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        self.lower_value_assignment(
            document,
            declaration,
            UnsupportedFamily::ActionDefinitionMember,
            node.value.value.as_ref(),
        )?;
        self.lower_perform_target(
            document,
            declaration,
            &node.value.target,
            ReferenceKind::References,
        )?;
        self.lower_perform_body(document, declaration, &node.value.body)
    }

    /// Retain every specialization of the grammar-owned perform declaration or reference.
    pub(crate) fn lower_perform_target(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        target: &PerformActionTarget,
        reference_kind: ReferenceKind,
    ) -> Result<(), ConstructionError> {
        let usage = match target {
            PerformActionTarget::Action(usage) => Some(usage.as_ref()),
            PerformActionTarget::Reference {
                action,
                specialization,
            } => {
                let span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(*action)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                self.push_reference(PendingReference {
                    source: declaration,
                    kind: reference_kind,
                    document,
                    local: *action,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?;
                specialization.as_deref()
            }
        };
        if let Some(usage) = usage {
            self.lower_usage_declaration_clauses(document, declaration, &usage.value, false, None)?;
        }
        Ok(())
    }

    /// Lowers the `PerformBody` owned by a `perform action` usage (BNF `PerformBodyElement`):
    /// `part`/`item`/`attribute` usages, `in`/`out` parameter-argument bindings, nested
    /// action-body content (an anonymous `perform action { ... }`'s own body, typed
    /// `ActionUsageBodyElement`, delegated to `lower_action_usage_body_element` rather than
    /// duplicating the control-flow dispatch here), and `variant` members (delegated to
    /// `lower_variant_usage`, the same function `PartUsageBodyElement::VariantUsage` uses) are all
    /// recognized.
    pub(crate) fn lower_perform_body(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        body: &PerformBody,
    ) -> Result<(), ConstructionError> {
        let PerformBody::Brace { elements, .. } = body else {
            return Ok(());
        };
        for element in elements {
            match &element.value {
                PerformBodyElement::PartUsage(part_usage) => {
                    self.lower_part_usage(document, Some(owner), part_usage)?;
                }
                PerformBodyElement::ItemUsage(item_usage) => {
                    self.lower_item_usage(document, Some(owner), item_usage)?;
                }
                PerformBodyElement::AttributeUsage(attribute) => {
                    self.lower_attribute_usage(document, Some(owner), attribute)?;
                }
                PerformBodyElement::Annotating(member) => {
                    self.lower_annotating_member(
                        document,
                        Some(owner),
                        UnsupportedFamily::ActionUsageMember,
                        member,
                    )?;
                }
                PerformBodyElement::Action(element) => {
                    self.lower_action_usage_body_element(document, owner, element)?;
                }
                PerformBodyElement::InOut(node) => {
                    self.lower_perform_inout_binding(document, owner, node)?;
                }
                PerformBodyElement::Variant(node) => {
                    self.lower_variant_usage(
                        document,
                        owner,
                        UnsupportedFamily::ActionUsageMember,
                        node,
                    )?;
                }
            }
        }
        Ok(())
    }

    /// Lowers a `perform` usage's `in`/`out <target> = <value>;` parameter-argument binding (BNF
    /// `PerformInOutBinding`, `ast::structure::PerformInOutBinding`, found only inside
    /// `PerformBody`) as its own anonymous `DeclarationKind::PerformParameterBinding` feature
    /// owned by `owner` (the enclosing `perform`'s own declaration), mirroring `lower_bind`'s
    /// shape: `target` is an authored reference to the invoked action's own declared parameter
    /// (not a new declared name, unlike `InOutDecl`'s own `in`/`out` shorthand), resolved directly
    /// as a `PerformParameterTarget` reference since it is already a structured
    /// `QualifiedReferenceId`; `value` is lowered through the ordinary
    /// `lower_constraint_expression` machinery, exactly like `Assign`'s RHS. `direction`
    /// (`in`/`out`/`inout`) is out of scope, matching `Bind`'s own "binding keyword prefix
    /// ignored" precedent.
    pub(crate) fn lower_perform_inout_binding(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<PerformInOutBinding>,
    ) -> Result<(), ConstructionError> {
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::PerformParameterBinding,
            None,
            node.span,
            DeclarationFacts {
                direction: direction_fact(Some(&node.value.direction)),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(node.value.target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: declaration,
            kind: ReferenceKind::PerformParameterTarget,
            document,
            local: node.value.target,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })?;
        self.push_evaluation_fact(
            declaration,
            self.constraint_expression_site(document, &node.value.value.value),
        );
        self.lower_constraint_expression(
            document,
            declaration,
            UnsupportedFamily::ActionUsageMember,
            &node.value.value,
        )
    }

    /// Lowers a `flow def` (BNF FlowDefinition), mirroring `lower_allocation_def`/
    /// `lower_occurrence_def`: ownership, membership, an optional `:>` specialization
    /// relationship, and owned attribute/part/item/nested-occurrence declarations plus `end`
    /// connector-end structure via the shared `lower_occurrence_body_element` walker
    /// (`FlowDef.body` is the same `DefinitionBody`/`OccurrenceBodyElement` shape
    /// `OccurrenceDef.body`/`AllocationDef.body` use). Flow-payload (`ref :>> payload : Type;`)
    /// and succession-flow semantics are explicitly out of scope here -- see
    /// `DeclarationKind::FlowDefinition`'s doc comment.
    pub(crate) fn lower_flow_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<FlowDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.value.identification.short_name)?;
        let (is_abstract, variation) =
            definition_prefix_node_modifiers(node.value.definition_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::FlowDefinition,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    is_abstract,
                    variation,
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
        self.lower_definition_body(document, declaration, &node.value.body)
    }

    /// Lowers the members of a shared `DefinitionBody` (`';' | '{' DefinitionBodyItem* '}'`):
    /// each `OccurrenceMember` through the occurrence-body dispatcher, recovery and
    /// parser-unsupported members kept visible.
    pub(crate) fn lower_definition_body(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        body: &DefinitionBody,
    ) -> Result<(), ConstructionError> {
        let DefinitionBody::Brace { elements, .. } = body else {
            return Ok(());
        };
        for element in elements {
            match &element.value {
                DefinitionBodyElement::Error(error) => {
                    self.push_recovery(document, error.span);
                }
                DefinitionBodyElement::OccurrenceMember(member) => {
                    self.lower_occurrence_body_element(document, owner, member)?;
                }
                DefinitionBodyElement::Unsupported(node) => {
                    self.push_unsupported(document, UnsupportedFamily::ParserUnsupported, node.span)
                }
            }
        }
        Ok(())
    }
}
