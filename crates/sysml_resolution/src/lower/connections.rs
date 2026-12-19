//! Phase 2 lowering — connectivity: ports, connections, interfaces, bindings, allocations.

use crate::lower::facts::definition_prefix_node_modifiers;
use crate::lower::facts::direction_node_fact;
use crate::lower::facts::multiplicity_facts;
use crate::lower::facts::occurrence_prefix_direction;
use crate::lower::facts::occurrence_prefix_modifiers;
use crate::lower::facts::portion_kind_node_fact;
use crate::lower::facts::DeclarationFacts;
use crate::lower::facts::DeclarationModifiers;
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
use sysml_v2_parser::ast::{
    Allocate, AllocationDef, AllocationUsage as ParserAllocationUsage, Bind, BindingConnectorUsage,
    ConnectStmt, ConnectionDef, ConnectionDefBody, ConnectionDefBodyElement, ConnectionEnd,
    ConnectionUsageMember as ParserConnectionUsage, DefinitionBody, DefinitionBodyElement, EndDecl,
    EndIdentity, Expression, InterfaceDef, InterfaceDefBody, InterfaceDefBodyElement, InterfaceEnd,
    InterfaceEndTarget, InterfacePart, InterfaceUsage as ParserInterfaceUsage,
    InterfaceUsageBodyElement, MembershipKind as ParserMembershipKind, Node, PortBody,
    PortBodyElement, PortDef, PortDefBody, PortDefBodyElement, PortUsage as ParserPortUsage,
    QualifiedReferenceId,
};

impl SemanticModelBuilder {
    /// Lowers a `port def` (BNF PortDefinition), mirroring `lower_part_def`:
    /// membership, an optional `:>` specialization relationship (participates in the shared
    /// Subclassification/FeatureTyping lexical lookup fixed point, see `DeclarationDomain::Type`
    /// in resolver.rs), and owned attribute/enum/nested-port members. Port-specific semantics
    /// (interface/flow binding, port conformance, connector-end validation) are explicitly out of
    /// scope; unrecognized body elements fall through to `unsupported_port_definition_member`.
    pub(crate) fn lower_port_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<PortDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.value.identification.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::PortDefinition,
            name,
            node.span,
            DeclarationFacts {
                short_name,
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
        if let PortDefBody::Brace { elements, .. } = &node.value.body {
            for element in elements {
                match &element.value {
                    PortDefBodyElement::Dependency(node) => {
                        self.lower_dependency(document, Some(declaration), node)?;
                    }
                    PortDefBodyElement::ExtendedDefinition(node) => {
                        self.lower_extended_definition(document, Some(declaration), node)?;
                    }
                    PortDefBodyElement::ExtendedUsage(node) => {
                        self.lower_extended_usage(document, Some(declaration), node)?;
                    }
                    PortDefBodyElement::Error(error) => {
                        self.push_recovery(document, error.span);
                    }
                    PortDefBodyElement::VariantUsage(node) => {
                        // New upstream member kind: kept visible as unsupported rather than dropped.
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::PortDefinitionMember,
                            node.span,
                        );
                    }
                    PortDefBodyElement::AttributeDef(attribute) => {
                        self.lower_attribute_def(document, Some(declaration), attribute)?;
                    }
                    PortDefBodyElement::AttributeUsage(attribute) => {
                        self.lower_attribute_usage(document, Some(declaration), attribute)?;
                    }
                    PortDefBodyElement::EnumerationUsage(enum_usage) => {
                        self.lower_enum_usage(document, Some(declaration), enum_usage)?;
                    }
                    PortDefBodyElement::PortUsage(port_usage) => {
                        self.lower_port_usage(document, Some(declaration), port_usage)?;
                    }
                    PortDefBodyElement::PartUsage(part_usage) => {
                        self.lower_part_usage(document, Some(declaration), part_usage)?;
                    }
                    PortDefBodyElement::ItemDef(item_def) => {
                        self.lower_item_def(document, Some(declaration), item_def)?;
                    }
                    PortDefBodyElement::ItemUsage(item_usage) => {
                        self.lower_item_usage(document, Some(declaration), item_usage)?;
                    }
                    PortDefBodyElement::Annotating(member) => {
                        self.lower_annotating_member(
                            document,
                            Some(declaration),
                            UnsupportedFamily::PortDefinitionMember,
                            member,
                        )?;
                    }
                    PortDefBodyElement::RefDecl(ref_decl) => {
                        self.lower_ref_decl(document, Some(declaration), ref_decl)?;
                    }
                    PortDefBodyElement::AliasDef(alias_def) => {
                        self.lower_alias_def(document, Some(declaration), alias_def)?;
                    }
                    PortDefBodyElement::InOutDecl(param) => {
                        self.lower_parameter_declaration(
                            document,
                            Some(declaration),
                            UnsupportedFamily::PortDefinitionMember,
                            param,
                        )?;
                    }
                    PortDefBodyElement::Unsupported(node) => self.push_unsupported(
                        document,
                        UnsupportedFamily::ParserUnsupported,
                        node.span,
                    ),
                    PortDefBodyElement::MetadataKeywordUsage(_) => self.push_unsupported(
                        document,
                        UnsupportedFamily::PortDefinitionMember,
                        element.span,
                    ),
                }
            }
        }
        Ok(())
    }

    /// Lowers a package/definition/usage-level `port` feature member (BNF PortUsage), mirroring
    /// `lower_part_usage`: ownership, membership, an optional `:`/`:>` typing/subclassification
    /// relationship (whose target may be conjugated, e.g. `port source : ~InputPort;` -- the
    /// polarity is carried as an explicit `RelationshipFlags::conjugated` fact via
    /// `lower_typing_relationship`, never folded into the reference target), `subsets`/
    /// `redefines`/`references`/`crosses`/`intersects` subsetting relationships, and owned
    /// attribute/nested-port members.
    pub(crate) fn lower_port_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserPortUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.name)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::PortUsage,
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
        if let Some((relationship, _)) = &node.value.subsets {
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
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::Crosses,
            &node.value.crosses,
        )?;
        if let Some(relationship) = &node.value.intersects {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        if let PortBody::Brace { elements, .. } = &node.value.body {
            for element in elements {
                match &element.value {
                    PortBodyElement::Dependency(node) => {
                        self.lower_dependency(document, Some(declaration), node)?;
                    }
                    PortBodyElement::ExtendedDefinition(node) => {
                        self.lower_extended_definition(document, Some(declaration), node)?;
                    }
                    PortBodyElement::ExtendedUsage(node) => {
                        self.lower_extended_usage(document, Some(declaration), node)?;
                    }
                    PortBodyElement::Error(error) => {
                        self.push_recovery(document, error.span);
                    }
                    PortBodyElement::PartUsage(part_usage) => {
                        self.lower_part_usage(document, Some(declaration), part_usage)?;
                    }
                    PortBodyElement::OccurrenceUsage(node) => {
                        self.lower_occurrence_usage(document, Some(declaration), node)?;
                    }
                    PortBodyElement::VariantUsage(node) => {
                        // New upstream member kind: kept visible as unsupported rather than dropped.
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::PortUsageMember,
                            node.span,
                        );
                    }
                    PortBodyElement::AttributeUsage(attribute) => {
                        self.lower_attribute_usage(document, Some(declaration), attribute)?;
                    }
                    PortBodyElement::PortUsage(port_usage) => {
                        self.lower_port_usage(document, Some(declaration), port_usage)?;
                    }
                    PortBodyElement::RefDecl(ref_decl) => {
                        self.lower_ref_decl(document, Some(declaration), ref_decl)?;
                    }
                    PortBodyElement::ItemUsage(item_usage) => {
                        self.lower_item_usage(document, Some(declaration), item_usage)?;
                    }
                    PortBodyElement::Annotating(member) => {
                        self.lower_annotating_member(
                            document,
                            Some(declaration),
                            UnsupportedFamily::PortDefinitionMember,
                            member,
                        )?;
                    }
                    PortBodyElement::InOutDecl(param) => {
                        self.lower_parameter_declaration(
                            document,
                            Some(declaration),
                            UnsupportedFamily::PortDefinitionMember,
                            param,
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Lowers a `connection def` (BNF ConnectionDefinition), mirroring `lower_port_def`:
    /// ownership, membership, an optional `:>` specialization relationship (participates in the
    /// shared Subclassification/FeatureTyping lexical lookup fixed point, see
    /// `DeclarationDomain::Type` in resolver.rs), and owned attribute/item/port/nested-connection
    /// members plus connector-end structure via `lower_connection_body`. Connector-end
    /// referential/multiplicity validation is explicitly out of scope; unrecognized body elements
    /// fall through to `unsupported_connection_definition_member`.
    pub(crate) fn lower_connection_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ConnectionDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.value.identification.short_name)?;
        let (is_abstract, variation) =
            definition_prefix_node_modifiers(node.value.definition_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::ConnectionDefinition,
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
        // `DefinitionExtensionKeyword*` (`#derivation`, `#multicausation`): metadata applications
        // whose `SemanticMetadata` `baseType` specializes the definition (KerML 7.4.13).
        self.lower_usage_extension_keywords(document, declaration, &node.value.extension_keywords)?;
        if let Some(relationship) = &node.value.specializes {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        self.lower_connection_body(document, declaration, &node.value.body)
    }

    /// Lowers a `def`-less `connection` usage (BNF `ConnectionUsage`, 8.2.2.13) the way every
    /// `OccurrenceUsagePrefix` family lowers: the prefix modifiers and its `#` extension keywords
    /// (metadata applications, so `#derivation connection d { … }` subsets `derivations` through
    /// its `SemanticMetadata` `baseType`), the typing and specialization clauses, a value, an
    /// inline `connect` clause, and the body through the same walker as `connection def`.
    pub(crate) fn lower_connection_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserConnectionUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.name)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::ConnectionUsage,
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
                multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                // `connect` ends are owned end features even when the usage has no brace body.
                // The body walker preserves a count that is already open.
                owned_end_feature_count: Some(0),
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
        if let Some(feature_value) = &node.value.value {
            self.record_feature_value(document, declaration, feature_value)?;
        }
        if let Some(relationship) = &node.value.typing {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        if let Some((relationship, _)) = &node.value.subsets {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        for relationship in [
            node.value.redefines.as_ref(),
            node.value.intersects.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::References,
            &node.value.references,
        )?;
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::Crosses,
            &node.value.crosses,
        )?;
        if let Some(connector) = &node.value.connector {
            for end in connector_part_ends(connector) {
                self.lower_connector_end(document, declaration, end)?;
            }
        }
        self.lower_connection_body(document, declaration, &node.value.body)
    }

    /// Shared body walker for `connection def`/`connection` usage bodies (both use
    /// `ConnectionDefBody`/`ConnectionDefBodyElement` -- there is no separate
    /// `ConnectionUsageBody`), mirroring `lower_state_def_body`'s single-walker pattern. `end`
    /// declarations and `connect` statements carry the connector-end structure; everything else
    /// beyond attribute/item/port/nested-part-usage members falls through to
    /// `unsupported_connection_definition_member`.
    pub(crate) fn lower_connection_body(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        body: &ConnectionDefBody,
    ) -> Result<(), ConstructionError> {
        let facts = self
            .declaration_facts
            .get_mut(declaration.index())
            .ok_or(ConstructionError::InvalidMembership)?;
        // A `connect` clause already opened the count. Resetting it would drop those ends.
        if facts.owned_end_feature_count.is_none() {
            facts.owned_end_feature_count = Some(0);
        }
        if let ConnectionDefBody::Brace { elements, .. } = body {
            for element in elements {
                match &element.value {
                    ConnectionDefBodyElement::Dependency(node) => {
                        self.lower_dependency(document, Some(declaration), node)?;
                    }
                    ConnectionDefBodyElement::ExtendedDefinition(node) => {
                        self.lower_extended_definition(document, Some(declaration), node)?;
                    }
                    ConnectionDefBodyElement::ExtendedUsage(node) => {
                        self.lower_extended_end_usage(document, declaration, node)?;
                    }
                    ConnectionDefBodyElement::DefaultReferenceUsage(node) => self
                        .lower_default_reference_usage(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ConnectionDefinitionMember,
                            node,
                        )?,
                    ConnectionDefBodyElement::Error(error) => {
                        self.push_recovery(document, error.span);
                        self.declaration_facts
                            .get_mut(declaration.index())
                            .ok_or(ConstructionError::InvalidMembership)?
                            .owned_end_feature_count = None;
                    }
                    ConnectionDefBodyElement::MetadataKeywordUsage(_) => self.push_unsupported(
                        document,
                        UnsupportedFamily::ConnectionDefinitionMember,
                        element.span,
                    ),
                    ConnectionDefBodyElement::Annotating(member) => {
                        self.lower_annotating_member(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ConnectionDefinitionMember,
                            member,
                        )?;
                    }
                    ConnectionDefBodyElement::EndDecl(end_decl) => {
                        self.lower_end_decl(document, declaration, end_decl)?;
                    }
                    ConnectionDefBodyElement::ConnectStmt(connect_stmt) => {
                        self.lower_connect_stmt(document, declaration, connect_stmt)?;
                    }
                    ConnectionDefBodyElement::AttributeDef(attribute) => {
                        self.lower_attribute_def(document, Some(declaration), attribute)?;
                    }
                    ConnectionDefBodyElement::AttributeUsage(attribute) => {
                        self.lower_attribute_usage(document, Some(declaration), attribute)?;
                    }
                    ConnectionDefBodyElement::ItemDef(item_def) => {
                        self.lower_item_def(document, Some(declaration), item_def)?;
                    }
                    ConnectionDefBodyElement::ItemUsage(item_usage) => {
                        self.lower_item_usage(document, Some(declaration), item_usage)?;
                    }
                    ConnectionDefBodyElement::PortDef(port_def) => {
                        self.lower_port_def(document, Some(declaration), port_def)?;
                    }
                    ConnectionDefBodyElement::PortUsage(port_usage) => {
                        self.lower_port_usage(document, Some(declaration), port_usage)?;
                    }
                    ConnectionDefBodyElement::PartUsage(part_usage) => {
                        self.lower_part_usage(document, Some(declaration), part_usage)?;
                    }
                    ConnectionDefBodyElement::OccurrenceUsage(occurrence_usage) => {
                        self.lower_occurrence_usage(document, Some(declaration), occurrence_usage)?;
                    }
                    ConnectionDefBodyElement::AssertConstraint(node) => {
                        self.lower_assert_constraint_member(document, declaration, node)?
                    }
                    ConnectionDefBodyElement::RefDecl(node) => {
                        self.lower_ref_decl(document, Some(declaration), node)?;
                    }
                    ConnectionDefBodyElement::SuccessionUsage(node) => self
                        .lower_succession_usage(
                            document,
                            declaration,
                            UnsupportedFamily::ConnectionDefinitionMember,
                            node,
                        )?,
                    // A connection definition body is a `DefinitionBody` (SysML BNF 664, 234), so
                    // its behavior members lower as they do in a part definition body.
                    ConnectionDefBodyElement::ActionDef(action_def) => {
                        self.lower_action_def(document, Some(declaration), action_def)?;
                    }
                    ConnectionDefBodyElement::ActionUsage(action_usage) => {
                        self.lower_action_usage(document, Some(declaration), action_usage)?;
                    }
                    ConnectionDefBodyElement::StateDef(state_def) => {
                        self.lower_state_def(document, Some(declaration), state_def)?;
                    }
                    ConnectionDefBodyElement::StateUsage(state_usage) => {
                        self.lower_state_usage(document, Some(declaration), state_usage)?;
                    }
                    ConnectionDefBodyElement::ExhibitState(node) => {
                        self.lower_exhibit_state(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ConnectionDefinitionMember,
                            node,
                        )?;
                    }
                    ConnectionDefBodyElement::CalcDef(calc_def) => {
                        self.lower_calc_def(document, Some(declaration), calc_def)?;
                    }
                    ConnectionDefBodyElement::CalcUsage(calc_usage) => {
                        self.lower_calc_usage(document, Some(declaration), calc_usage)?;
                    }
                    ConnectionDefBodyElement::ConstraintDef(constraint_def) => {
                        self.lower_constraint_def(document, Some(declaration), constraint_def)?;
                    }
                    ConnectionDefBodyElement::ConstraintUsage(constraint_usage) => {
                        self.lower_constraint_usage(document, Some(declaration), constraint_usage)?;
                    }
                    ConnectionDefBodyElement::Perform(perform) => {
                        self.lower_perform(document, Some(declaration), perform)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Lowers an `end` declaration inside a connection/interface def body (BNF `EndDecl`) as its
    /// own nested declaration: a normal declared label, a `#original`/`#derive` derivation role,
    /// or the simple name of a leading `:>>` redefinition when the end has no label of its own.
    /// An optional `:` typing relationship, a `:>>` redefinition, and an optional `::>`/
    /// `references` reference-subsetting relationship are authored references. `crosses` and
    /// nested usage bodies stay unlowered.
    pub(crate) fn lower_end_decl(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<EndDecl>,
    ) -> Result<(), ConstructionError> {
        let name = match &node.value.identity {
            EndIdentity::Declaration(label) => {
                self.intern_declaration_name(document, Some(*label))?
            }
            EndIdentity::Anonymous => self
                .redefinition_simple_name(document, node.value.redefines.as_ref())?
                .into(),
        };
        let positional_end = self.next_positional_end_ordinal(owner)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        // `DefaultReferenceUsage = ( isEnd ?= 'end' )? RefPrefix UsageDeclaration ...` (SysML
        // BNF 630) is the one production that spells `end` beside a `RefPrefix`, so `end derived
        // x : T;` and `end in x : T;` are the textual spellings that reach KerML's
        // `validateFeatureEndNoDirection` and
        // `validateFeatureEndNotDerivedAbstractCompositeOrPortion`; the prefix is published as
        // the same modifier facts every other usage records.
        let prefix = &node.value.ref_prefix;
        let (is_abstract, variation) = definition_prefix_node_modifiers(prefix.variance.as_ref());
        // `DefaultInterfaceEnd : PortUsage = isEnd ?= 'end' Usage` (SysML 8.2.2.14.1): every end
        // of an interface is a `PortUsage` (`InterfaceDefinition::interfaceEnd : PortUsage`,
        // 8.3.14.2). Other connector ends keep the connection-usage placeholder that
        // `declaration_family` documents.
        let kind = match self.declarations[owner.index()].kind {
            DeclarationKind::InterfaceDefinition | DeclarationKind::InterfaceUsage => {
                DeclarationKind::PortUsage
            }
            _ => DeclarationKind::ConnectionUsage,
        };
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            kind,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    is_abstract,
                    variation,
                    derived: prefix.derived_span.is_some(),
                    constant: prefix.constant_span.is_some(),
                    ..DeclarationModifiers::default()
                },
                direction: direction_node_fact(prefix.direction.as_ref()),
                multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                positional_end: Some(positional_end),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        // `ExtendedUsage`'s `UsageExtensionKeyword+` (`end #original r1 : Req1;`, `end #cause c :
        // C;`): metadata applications on the end, whose `SemanticMetadata` `baseType` makes it
        // subset the library feature (`originalRequirements`, `causes`, ...).
        self.lower_usage_extension_keywords(document, declaration, &node.value.extension_keywords)?;
        if let Some(relationship) = &node.value.typing {
            self.lower_typing_relationship(document, declaration, relationship)?;
        }
        // A reference-only end (`end e ::> target;`) names the connected feature.
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::ConnectorEnd,
            &node.value.references,
        )?;
        // `end e ::> a :> b`: an ordinary subsetting beside the reference subsetting.
        if let Some(relationship) = &node.value.subsets {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        if let Some(relationship) = &node.value.redefines {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        Ok(())
    }

    /// The simple name of a `:>>` target, used when an end has no declaration label of its own
    /// (`end :>> originalRequirement ::> need`).
    fn redefinition_simple_name(
        &mut self,
        document: DocumentIdx,
        relationship: Option<&Node<sysml_v2_parser::ast::SubsettingRelationship>>,
    ) -> Result<Option<crate::model::NameId>, ConstructionError> {
        let Some(relationship) = relationship else {
            return Ok(None);
        };
        let Some(target) = relationship.value.target.first().copied() else {
            return Ok(None);
        };
        let decoded = {
            let parsed = &self.documents[document.index()].parsed;
            let reference = parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?;
            let last = reference
                .segments
                .len()
                .checked_sub(1)
                .ok_or(ConstructionError::InvalidParserReference)?;
            reference
                .segment_decoded_text(last)
                .ok_or(ConstructionError::InvalidParserReference)?
                .into_owned()
        };
        self.intern_declared_name(&decoded)
    }

    /// Lowers an inline `connect from to to (, extra)*` statement (BNF `ConnectStmt`) as
    /// `ConnectorEnd` references from the owning connection def/usage declaration to each end's
    /// target. `ConnectionUsage`'s body is `UsageBody`, so a braced body owns the whole usage
    /// member set; a `connect` statement mints no declaration of its own, so those members have no
    /// element to belong to and stay explicitly unsupported (see the body walk below).
    pub(crate) fn lower_connect_stmt(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<ConnectStmt>,
    ) -> Result<(), ConstructionError> {
        for end in connector_part_ends(&node.value.connector) {
            self.lower_connector_end(document, owner, end)?;
        }
        // `ConnectionUsage`'s body is `UsageBody`, so a braced `connect a to b { ... }` owns the
        // whole usage member set. A `connect` statement mints no declaration of its own -- its ends
        // are lowered directly against the enclosing `owner` -- so there is nothing for those
        // members to belong to, and attributing them to `owner` would report them as its own. They
        // stay an explicit unsupported member of the enclosing connection scope until the statement
        // form owns a declaration.
        for element in node.value.body.members() {
            self.push_unsupported(
                document,
                UnsupportedFamily::ConnectionDefinitionMember,
                element.span,
            );
        }
        Ok(())
    }

    /// Counts one owned end feature on a connector whose end is not a nested declaration.
    ///
    /// Named `end` members and labeled `connect` ends already increment the count when they are
    /// lowered as declarations. A bare `connect a to b` end and an interface end publish only a
    /// connector-end reference, which is still an owned end feature for the binary-connection
    /// predicates.
    fn note_owned_end_feature(&mut self, owner: DeclarationId) -> Result<(), ConstructionError> {
        let facts = self
            .declaration_facts
            .get_mut(owner.index())
            .ok_or(ConstructionError::InvalidMembership)?;
        match facts.owned_end_feature_count {
            Some(count) => {
                facts.owned_end_feature_count =
                    Some(count.checked_add(1).ok_or(ConstructionError::Capacity)?);
            }
            None => facts.owned_end_feature_count = Some(1),
        }
        Ok(())
    }

    /// Lowers one connector end (`ConnectionEnd`, used by both `ConnectStmt` and
    /// `ConnectionUsageMember`'s inline `connect` clause): its path expression is a structured
    /// `Expression` (not a flattened string), so a simple/qualified name (`Expression::FeatureRef`)
    /// resolves as an authored `ConnectorEnd` reference through the same shared lexical lookup as
    /// `AliasBinding`. A dotted feature-chain path (`Expression::MemberAccess`, e.g. `t.bead`)
    /// resolves as a `ReferenceKind::MemberAccessOperand` reference instead (see its doc comment
    /// for the algorithm), through the typed member-access lowering path.
    /// Any other expression shape is left as an explicit `unsupported_connection_definition_member`
    /// diagnostic rather than a fabricated or partial resolution.
    pub(crate) fn lower_connector_end(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<ConnectionEnd>,
    ) -> Result<(), ConstructionError> {
        // `ConnectorEnd = ... ( declaredName = Name ReferencesKeyword )? OwnedReferenceSubsetting`
        // (SysML BNF 998-1002): `connect bead references t.bead to ...` declares the end feature
        // `bead` and subsets `t.bead` through it. The named end is the same positional end
        // declaration `lower_end_decl` mints for `end bead ::> t.bead;`, so both spellings
        // publish one shape; the bare end keeps sourcing its reference at the connector.
        let owner = match &node.value.declared_name {
            Some(declared) => {
                let name = self.intern_declaration_name(document, Some(declared.name))?;
                let positional_end = self.next_positional_end_ordinal(owner)?;
                let end = self.push_typed_declaration(
                    document,
                    Some(owner),
                    DeclarationKind::ConnectionUsage,
                    name,
                    node.span,
                    DeclarationFacts {
                        cross_multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                        positional_end: Some(positional_end),
                        ..DeclarationFacts::none()
                    },
                )?;
                self.push_membership(end, MembershipKind::Feature, Visibility::Default, node.span)?;
                end
            }
            None => {
                self.note_owned_end_feature(owner)?;
                owner
            }
        };
        match &node.value.expression.value {
            Expression::FeatureRef(target) => {
                let span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(*target)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                self.push_reference(PendingReference {
                    source: owner,
                    kind: ReferenceKind::ConnectorEnd,
                    document,
                    local: *target,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?;
            }
            Expression::MemberAccess { .. } | Expression::FeatureChainRef(_) => {
                if self
                    .push_member_access_expression(owner, document, &node.value.expression)?
                    .is_none()
                {
                    self.push_unsupported(
                        document,
                        UnsupportedFamily::ConnectionDefinitionMember,
                        node.span,
                    );
                }
            }
            _ => self.push_unsupported(
                document,
                UnsupportedFamily::ConnectionDefinitionMember,
                node.span,
            ),
        }
        Ok(())
    }

    /// Lowers an `interface def` (BNF InterfaceDefinition), mirroring `lower_connection_def`:
    /// ownership, membership, an optional `:>` specialization relationship (participates in the
    /// shared Subclassification/FeatureTyping lexical lookup fixed point, see
    /// `DeclarationDomain::Type` in resolver.rs), and owned attribute/item/port/flow members plus
    /// connector-end structure via `lower_interface_body`, reusing the same `end`/`connect`
    /// `ReferenceKind::ConnectorEnd` machinery `lower_connection_def` uses (interface ends are
    /// semantically the same kind of fact). `interface` usage lowering is deferred -- see
    /// `DeclarationKind::InterfaceDefinition`'s doc comment and planning/UPSTREAM_PARSER_GAPS.md #6.
    pub(crate) fn lower_interface_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<InterfaceDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.value.identification.short_name)?;
        let (is_abstract, variation) =
            definition_prefix_node_modifiers(node.value.definition_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::InterfaceDefinition,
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
        self.lower_interface_body(document, declaration, &node.value.body)
    }

    /// Body walker for `interface def` bodies (`InterfaceDefBody`/`InterfaceDefBodyElement`),
    /// mirroring `lower_connection_body`. `end` declarations and `connect` statements carry the
    /// connector-end structure through the same `lower_end_decl`/`lower_connect_stmt` helpers
    /// `connection def` uses; everything else beyond attribute/item/port/part members falls through to
    /// `unsupported_interface_definition_member`.
    pub(crate) fn lower_interface_body(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        body: &InterfaceDefBody,
    ) -> Result<(), ConstructionError> {
        let facts = self
            .declaration_facts
            .get_mut(declaration.index())
            .ok_or(ConstructionError::InvalidMembership)?;
        if facts.owned_end_feature_count.is_none() {
            facts.owned_end_feature_count = Some(0);
        }
        if let InterfaceDefBody::Brace { elements, .. } = body {
            for element in elements {
                match &element.value {
                    InterfaceDefBodyElement::Dependency(node) => {
                        self.lower_dependency(document, Some(declaration), node)?;
                    }
                    InterfaceDefBodyElement::ExtendedDefinition(node) => {
                        self.lower_extended_definition(document, Some(declaration), node)?;
                    }
                    InterfaceDefBodyElement::InterfaceUsage(node) => {
                        self.lower_interface_usage(document, Some(declaration), node)?
                    }
                    InterfaceDefBodyElement::Error(error) => {
                        self.push_recovery(document, error.span);
                    }
                    InterfaceDefBodyElement::ConstraintUsage(node) => {
                        // New upstream member kind: kept visible as unsupported rather than dropped.
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::InterfaceDefinitionMember,
                            node.span,
                        );
                    }
                    InterfaceDefBodyElement::MetadataKeywordUsage(_) => self.push_unsupported(
                        document,
                        UnsupportedFamily::InterfaceDefinitionMember,
                        element.span,
                    ),
                    InterfaceDefBodyElement::Annotating(member) => {
                        self.lower_annotating_member(
                            document,
                            Some(declaration),
                            UnsupportedFamily::InterfaceDefinitionMember,
                            member,
                        )?;
                    }
                    InterfaceDefBodyElement::EndDecl(end_decl) => {
                        self.lower_end_decl(document, declaration, end_decl)?;
                    }
                    InterfaceDefBodyElement::ConnectStmt(connect_stmt) => {
                        self.lower_connect_stmt(document, declaration, connect_stmt)?;
                    }
                    InterfaceDefBodyElement::AttributeDef(attribute) => {
                        self.lower_attribute_def(document, Some(declaration), attribute)?;
                    }
                    InterfaceDefBodyElement::AttributeUsage(attribute) => {
                        self.lower_attribute_usage(document, Some(declaration), attribute)?;
                    }
                    InterfaceDefBodyElement::ItemDef(item_def) => {
                        self.lower_item_def(document, Some(declaration), item_def)?;
                    }
                    InterfaceDefBodyElement::ItemUsage(item_usage) => {
                        self.lower_item_usage(document, Some(declaration), item_usage)?;
                    }
                    InterfaceDefBodyElement::PortDef(port_def) => {
                        self.lower_port_def(document, Some(declaration), port_def)?;
                    }
                    InterfaceDefBodyElement::PortUsage(port_usage) => {
                        self.lower_port_usage(document, Some(declaration), port_usage)?;
                    }
                    // `StructureUsageElement` admits `PartUsage`, including `end part`, exactly
                    // as in an interface usage body.
                    InterfaceDefBodyElement::PartUsage(node) => {
                        self.lower_part_usage(document, Some(declaration), node)?;
                    }
                    InterfaceDefBodyElement::RefDecl(node) => {
                        self.lower_ref_decl(document, Some(declaration), node)?;
                    }
                    InterfaceDefBodyElement::FlowUsage(node) => {
                        self.lower_flow_usage(document, declaration, node)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Lowers a package/definition/usage-level `interface` feature member (BNF InterfaceUsage),
    /// mirroring `lower_connection_usage`: ownership, membership, an optional `:` typing target,
    /// `subsets`/`redefines`/`references` relationships, and connector-end structure (`connect`
    /// endpoints via `lower_interface_connector_expression`, reusing the same
    /// `ReferenceKind::ConnectorEnd` machinery `interface def`/`connection` usage use). Resolved
    /// upstream in `0757de13` (planning/UPSTREAM_PARSER_GAPS.md #6).
    pub(crate) fn lower_interface_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserInterfaceUsage>,
    ) -> Result<(), ConstructionError> {
        let no_multiplicity_modifiers = sysml_v2_parser::ast::MultiplicityModifiers::default();
        let (prefix, name, short_name, interface_type, multiplicity, multiplicity_modifiers) =
            match &node.value {
                ParserInterfaceUsage::TypedConnect {
                    prefix,
                    name,
                    short_name,
                    interface_type,
                    multiplicity,
                    multiplicity_modifiers,
                    ..
                }
                | ParserInterfaceUsage::Declaration {
                    prefix,
                    name,
                    short_name,
                    interface_type,
                    multiplicity,
                    multiplicity_modifiers,
                    ..
                } => (
                    prefix,
                    *name,
                    *short_name,
                    interface_type.as_ref(),
                    multiplicity.as_deref(),
                    multiplicity_modifiers,
                ),
                // The `connect`-only shape (`interface a to b;`) declares no name, typing or
                // multiplicity.
                ParserInterfaceUsage::Connection { prefix, .. } => {
                    (prefix, None, None, None, None, &no_multiplicity_modifiers)
                }
            };
        let (subsets, redefines, references, ends, body) = match &node.value {
            ParserInterfaceUsage::TypedConnect {
                subsets,
                redefines,
                references,
                part,
                body,
                ..
            } => (
                subsets.as_ref(),
                redefines.as_ref(),
                references.as_slice(),
                Some(part),
                body,
            ),
            ParserInterfaceUsage::Connection {
                subsets,
                redefines,
                part,
                body,
                ..
            } => (
                subsets.as_ref(),
                redefines.as_ref(),
                &[][..],
                Some(part),
                body,
            ),
            ParserInterfaceUsage::Declaration {
                subsets,
                redefines,
                references,
                body,
                ..
            } => (
                subsets.as_ref(),
                redefines.as_ref(),
                references.as_slice(),
                None,
                body,
            ),
        };
        let name = self.intern_declaration_name(document, name)?;
        let short_name = self.intern_short_name(document, short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::InterfaceUsage,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    ordered: multiplicity_modifiers.is_ordered(),
                    nonunique: !multiplicity_modifiers.is_unique(),
                    ..occurrence_prefix_modifiers(prefix)
                },
                direction: occurrence_prefix_direction(prefix),
                portion_kind: portion_kind_node_fact(prefix.portion()),
                multiplicity: multiplicity_facts(multiplicity),
                owned_end_feature_count: Some(0),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        self.lower_occurrence_prefix_members(document, declaration, prefix)?;
        if let Some(type_reference) = interface_type {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(*type_reference)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            self.push_reference(PendingReference {
                source: declaration,
                kind: ReferenceKind::FeatureTyping,
                document,
                local: *type_reference,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
        }
        if let Some(relationship) = subsets {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        if let Some(relationship) = redefines {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        self.lower_single_target_subsettings(
            document,
            declaration,
            ReferenceKind::References,
            references,
        )?;
        if let Some(part) = ends {
            self.lower_interface_part(document, declaration, part)?;
        }
        for element in body.members() {
            match &element.value {
                InterfaceUsageBodyElement::Dependency(node) => {
                    self.lower_dependency(document, Some(declaration), node)?;
                }
                InterfaceUsageBodyElement::ExtendedDefinition(node) => {
                    self.lower_extended_definition(document, Some(declaration), node)?;
                }
                InterfaceUsageBodyElement::PartUsage(node) => {
                    self.lower_part_usage(document, Some(declaration), node)?;
                }
                InterfaceUsageBodyElement::InterfaceUsage(node) => {
                    self.lower_interface_usage(document, Some(declaration), node)?
                }
                InterfaceUsageBodyElement::AttributeUsage(node) => {
                    self.lower_attribute_usage(document, Some(declaration), node)?
                }
                InterfaceUsageBodyElement::SuccessionUsage(node) => self.lower_succession_usage(
                    document,
                    declaration,
                    UnsupportedFamily::InterfaceDefinitionMember,
                    node,
                )?,
                InterfaceUsageBodyElement::Annotating(member) => {
                    self.lower_annotating_member(
                        document,
                        Some(declaration),
                        UnsupportedFamily::InterfaceDefinitionMember,
                        member,
                    )?;
                }
                InterfaceUsageBodyElement::EndDecl(end_decl) => {
                    self.lower_end_decl(document, declaration, end_decl.as_ref())?;
                }
                InterfaceUsageBodyElement::Error(error) => {
                    self.push_recovery(document, error.span);
                }
                InterfaceUsageBodyElement::FlowUsage(flow) => {
                    self.lower_flow_usage(document, declaration, flow.as_ref())?;
                }
                InterfaceUsageBodyElement::Perform(perform) => {
                    self.lower_perform(document, Some(declaration), perform.as_ref())?;
                }
                InterfaceUsageBodyElement::PortUsage(port_usage) => {
                    self.lower_port_usage(document, Some(declaration), port_usage)?;
                }
                InterfaceUsageBodyElement::RefRedef { .. } => self.push_unsupported(
                    document,
                    UnsupportedFamily::InterfaceDefinitionMember,
                    element.span,
                ),
            }
        }
        Ok(())
    }

    /// Lowers an `InterfacePart` -- the binary `<from> to <to>` pair or the parenthesized n-ary
    /// end list upstream now models -- as `ConnectorEnd` references, one per authored endpoint.
    pub(crate) fn lower_interface_part(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        part: &Node<InterfacePart>,
    ) -> Result<(), ConstructionError> {
        match &part.value {
            InterfacePart::Binary { from, to, .. } => {
                self.lower_interface_end(document, owner, from)?;
                self.lower_interface_end(document, owner, to)?;
            }
            InterfacePart::Nary { ends, .. } => {
                for member in ends {
                    self.lower_interface_end(document, owner, &member.end)?;
                }
            }
        }
        Ok(())
    }

    /// Lowers one `InterfaceEnd` as a `ConnectorEnd` reference. The production owns a required
    /// reference subsetting, so the endpoint target is a source-backed qualified reference rather
    /// than an expression; an optional declaration label (`left ::> port`) is not itself a
    /// reference and is not lowered here.
    pub(crate) fn lower_interface_end(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        end: &Node<InterfaceEnd>,
    ) -> Result<(), ConstructionError> {
        let target = match &end.value.target {
            InterfaceEndTarget::Direct(target) => *target,
            InterfaceEndTarget::Named { target, .. } => *target,
        };
        self.note_owned_end_feature(owner)?;
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: owner,
            kind: ReferenceKind::ConnectorEnd,
            document,
            local: target,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })?;
        Ok(())
    }

    /// Lowers one `from`/`to` interface-connect endpoint expression as a `ConnectorEnd`
    /// reference, mirroring `lower_connector_end` but operating directly on a bare
    /// `Node<Expression>` (rather than the `Node<ConnectionEnd>` wrapper `connection` usage's
    /// `connect_from`/`connect_to` use).
    #[allow(dead_code)]
    pub(crate) fn lower_interface_connector_expression(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<Expression>,
    ) -> Result<(), ConstructionError> {
        match &node.value {
            Expression::FeatureRef(target) => {
                let span = self.documents[document.index()]
                    .parsed
                    .qualified_reference(*target)
                    .ok_or(ConstructionError::InvalidParserReference)?
                    .metadata
                    .span;
                self.push_reference(PendingReference {
                    source: owner,
                    kind: ReferenceKind::ConnectorEnd,
                    document,
                    local: *target,
                    flags: RelationshipFlags::default(),
                    span,
                    import: None,
                })?;
            }
            Expression::MemberAccess { .. } | Expression::FeatureChainRef(_) => {
                if self
                    .push_member_access_expression(owner, document, node)?
                    .is_none()
                {
                    self.push_unsupported(
                        document,
                        UnsupportedFamily::InterfaceDefinitionMember,
                        node.span,
                    );
                }
            }
            _ => self.push_unsupported(
                document,
                UnsupportedFamily::InterfaceDefinitionMember,
                node.span,
            ),
        }
        Ok(())
    }

    /// Lowers an `allocate <source> to <target>;` body element (BNF `Allocate`, `ast::Allocate`)
    /// found inside a part def/part usage/occurrence body -- the shorthand allocation
    /// *statement* form, which asserts an allocation relationship between two already-declared
    /// elements without introducing a new named allocation usage (genuinely distinct from
    /// `AllocationDefinition`/`AllocationUsage`, the declaration forms lowered in `04274711`).
    /// Mirrors `lower_satisfy`: an anonymous `DeclarationKind::Allocate` feature owned by `owner`,
    /// with `source`/`target` lowered as authored `AllocateSource`/`AllocateTarget` references
    /// when they are a simple/qualified name (`Expression::FeatureRef`), resolved through the
    /// same `DeclarationDomain::Any` lexical lookup fixed point `Satisfy`/`Succession` use.
    /// Unlike a satisfy usage, `Allocate` has no reference/declaration alternative to gate on. Its
    /// body is `UsageBody = DefinitionBody`, the same part-usage member set `Bind`'s body uses, so
    /// members are lowered against the anonymous allocate declaration through the shared
    /// `lower_part_usage_body_element` walker.
    pub(crate) fn lower_allocate(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<Allocate>,
    ) -> Result<(), ConstructionError> {
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::Allocate,
            None,
            node.span,
            // `ast::Allocate` carries only its source/target ends, lowered as references.
            DeclarationFacts::none(),
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        self.lower_satisfy_operand(
            document,
            declaration,
            family,
            ReferenceKind::AllocateSource,
            &node.value.source,
        )?;
        self.lower_satisfy_operand(
            document,
            declaration,
            family,
            ReferenceKind::AllocateTarget,
            &node.value.target,
        )?;
        for element in node.value.body.members() {
            self.lower_part_usage_body_element(document, declaration, family, element)?;
        }
        Ok(())
    }

    /// Lowers a `bind <source> = <target>;` body element (BNF `Bind`, `ast::Bind`) found inside a
    /// part def/part usage/action def/action usage body -- the shorthand binding-connector
    /// *statement* form, which asserts a binding-connector relationship between two
    /// already-declared elements without introducing a new named binding-connector usage. Mirrors
    /// `lower_allocate`: an anonymous `DeclarationKind::Bind` feature owned by `owner`, with
    /// `left`/`right` lowered as authored `BindSource`/`BindTarget` references when they are a
    /// simple/qualified name (`Expression::FeatureRef`), resolved through the same
    /// `DeclarationDomain::Any` lexical lookup fixed point `Satisfy`/`Allocate` use (reusing
    /// `lower_satisfy_operand` directly). The optional `binding <name>`/`: Type`/multiplicity
    /// prefix on either end is out of scope. `Bind`'s body (BNF `Bind`'s `UsageBody`) is typed
    /// `PartUsageBody` -- the same part-usage member set
    /// `PartUsageBody` uses (see its own doc comment) -- so each element dispatches through the
    /// shared `lower_part_usage_body_element`, owned by this `Bind`'s own anonymous declaration,
    /// rather than the blanket "every element unsupported" fallback used before that dispatcher
    /// was factored out of `lower_part_usage`.
    pub(crate) fn lower_bind(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<Bind>,
    ) -> Result<(), ConstructionError> {
        // `'binding' UsageDeclaration`: the optional `binding <s> name` prefix is the binding
        // connector's own `Identification`. The bare `bind a = b;` form has neither part.
        let name = self.intern_declaration_name(document, node.value.binding_name)?;
        let short_name = self.intern_short_name(document, node.value.binding_short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::Bind,
            name,
            node.span,
            // The two bound operands are lowered as references below.
            DeclarationFacts {
                short_name,
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        self.lower_satisfy_operand(
            document,
            declaration,
            family,
            ReferenceKind::BindSource,
            &node.value.left,
        )?;
        self.lower_satisfy_operand(
            document,
            declaration,
            family,
            ReferenceKind::BindTarget,
            &node.value.right,
        )?;
        for element in node.value.body.members() {
            self.lower_part_usage_body_element(document, declaration, family, element)?;
        }
        Ok(())
    }

    /// Lowers a package-level `binding ... left = right;` element (BNF `BindingConnectorUsage`,
    /// `ast::BindingConnectorUsage`) -- the keyword-less sibling of `Bind` (see its doc comment),
    /// same binding-connector-statement semantics as `lower_bind` but with `left`/`right` already
    /// structured `QualifiedReferenceId`s rather than `Expression`s, so they resolve directly
    /// through the same `DeclarationDomain::Any` lexical lookup fixed point as `AliasBinding`
    /// (mirroring `lower_alias_def`'s single-reference shape, applied twice). The `all`/name/
    /// multiplicity prefix and any real content in the braced body are out of scope, matching
    /// `Bind`'s own scope boundary.
    pub(crate) fn lower_binding_connector_usage(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<BindingConnectorUsage>,
    ) -> Result<(), ConstructionError> {
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::Bind,
            None,
            node.span,
            DeclarationFacts {
                short_name,
                multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                ..DeclarationFacts::none()
            },
        )?;
        self.push_membership(
            declaration,
            MembershipKind::Feature,
            Visibility::Default,
            node.span,
        )?;
        self.lower_binding_connector_operand(
            document,
            declaration,
            ReferenceKind::BindSource,
            node.value.left,
        )?;
        self.lower_binding_connector_operand(
            document,
            declaration,
            ReferenceKind::BindTarget,
            node.value.right,
        )?;
        for element in node.value.body.members() {
            self.lower_part_usage_body_element(document, declaration, family, element)?;
        }
        Ok(())
    }

    /// Lowers one `BindingConnectorUsage` operand (`left`/`right`), mirroring `lower_alias_def`'s
    /// `AliasDef::target` handling: an already-structured `QualifiedReferenceId` resolves directly
    /// as an authored reference of `kind` through the shared `DeclarationDomain::Any` lexical
    /// lookup, with no expression-shape gating (`BindingConnectorUsage`'s ends are never a general
    /// `Expression`, unlike `Bind`'s).
    pub(crate) fn lower_binding_connector_operand(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        kind: ReferenceKind,
        target: QualifiedReferenceId,
    ) -> Result<(), ConstructionError> {
        let span = self.documents[document.index()]
            .parsed
            .qualified_reference(target)
            .ok_or(ConstructionError::InvalidParserReference)?
            .metadata
            .span;
        self.push_reference(PendingReference {
            source: owner,
            kind,
            document,
            local: target,
            flags: RelationshipFlags::default(),
            span,
            import: None,
        })?;
        Ok(())
    }

    /// Lowers an `allocation def` (BNF AllocationDefinition), mirroring `lower_occurrence_def`:
    /// ownership, membership, an optional `:>` specialization relationship, and owned
    /// attribute/part/item/nested-occurrence declarations plus `end` connector-end structure via
    /// the shared `lower_occurrence_body_element` walker (`AllocationDef.body` is the same
    /// `DefinitionBody`/`OccurrenceBodyElement` shape `OccurrenceDef.body` uses). Allocation-
    /// specific semantics (the `allocate ... to ...` binding itself) are explicitly out of scope
    /// here -- see `DeclarationKind::AllocationDefinition`'s doc comment.
    pub(crate) fn lower_allocation_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<AllocationDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.value.identification.short_name)?;
        let (is_abstract, variation) =
            definition_prefix_node_modifiers(node.value.definition_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::AllocationDefinition,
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
        let DefinitionBody::Brace { elements, .. } = &node.value.body else {
            return Ok(());
        };
        for element in elements {
            match &element.value {
                DefinitionBodyElement::Error(error) => {
                    self.push_recovery(document, error.span);
                }
                DefinitionBodyElement::OccurrenceMember(member) => {
                    self.lower_occurrence_body_element(document, declaration, member)?;
                }
                DefinitionBodyElement::Unsupported(node) => {
                    self.push_unsupported(document, UnsupportedFamily::ParserUnsupported, node.span)
                }
            }
        }
        Ok(())
    }

    /// Lowers a named `allocation` usage from the parser-owned usage header and connector ends.
    /// This is distinct from the anonymous `allocate source to target` statement lowered by
    /// `lower_allocate`, but publishes the same directional endpoint kinds.
    pub(crate) fn lower_allocation_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserAllocationUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.name)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::Allocate,
            name,
            node.span,
            DeclarationFacts {
                short_name,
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
        if let Some(source) = &node.value.source {
            self.lower_kerml_connector_end(
                document,
                declaration,
                ReferenceKind::AllocateSource,
                source,
            )?;
        }
        if let Some(target) = &node.value.target {
            self.lower_kerml_connector_end(
                document,
                declaration,
                ReferenceKind::AllocateTarget,
                target,
            )?;
        }
        // The n-ary `allocate ( e1, e2, ... )` form: as for any Connector, the first end is the
        // source feature and the rest are target features (KerML 8.3.4.5.3).
        for (position, end) in node.value.nary_ends.iter().enumerate() {
            self.lower_kerml_connector_end(
                document,
                declaration,
                if position == 0 {
                    ReferenceKind::AllocateSource
                } else {
                    ReferenceKind::AllocateTarget
                },
                end,
            )?;
        }
        let DefinitionBody::Brace { elements, .. } = &node.value.body else {
            return Ok(());
        };
        for element in elements {
            match &element.value {
                DefinitionBodyElement::Error(error) => {
                    self.push_recovery(document, error.span);
                }
                DefinitionBodyElement::OccurrenceMember(member) => {
                    self.lower_occurrence_body_element(document, declaration, member)?;
                }
                DefinitionBodyElement::Unsupported(node) => {
                    self.push_unsupported(document, UnsupportedFamily::ParserUnsupported, node.span)
                }
            }
        }
        Ok(())
    }

    /// Lowers a keyword-less bare `connect <from> to <to> [:> <subsets>] [:>> <redefines>]
    /// { ... }` connector member (BNF `Connect`, `structure.rs` struct `Connect`, distinct from
    /// the `connect ... to ...;` sub-clause of an already-dispatched connector production modeled
    /// by `ConnectStmt`/`lower_connect_stmt`), e.g. a top-level `connect a to b;` package member.
    /// Sourced directly at the enclosing `owner` declaration (no separate declaration is
    /// synthesized), mirroring `lower_connect_stmt`'s anonymous shape: `from`/`to` resolve
    /// through the shared `lower_connector_end` walker, and an optional `:>`/`:>>` `subsets`/
    /// `redefines` clause resolves through the shared `lower_subsetting_relationship` helper.
    pub(crate) fn lower_bare_connect(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        family: UnsupportedFamily,
        node: &Node<sysml_v2_parser::ast::Connect>,
    ) -> Result<(), ConstructionError> {
        let declaration = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::BareConnect,
            None,
            node.span,
            // A synthesized scope giving the bare `connect a to b;` ends a lexical owner. Its end
            // count starts at zero, as a connection usage's does, so a named (`references`) end,
            // which is its own end declaration, is counted alongside a bare one.
            DeclarationFacts {
                modifiers: occurrence_prefix_modifiers(&node.value.prefix),
                direction: occurrence_prefix_direction(&node.value.prefix),
                portion_kind: portion_kind_node_fact(node.value.prefix.portion()),
                owned_end_feature_count: Some(0),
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
            node.span,
        )?;
        self.lower_occurrence_prefix_members(document, declaration, &node.value.prefix)?;
        for end in connector_part_ends(&node.value.connector) {
            self.lower_connector_end(document, declaration, end)?;
        }
        if let Some(relationship) = &node.value.subsets {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        if let Some(relationship) = &node.value.redefines {
            self.lower_subsetting_relationship(document, declaration, relationship)?;
        }
        for element in node.value.body.members() {
            self.lower_part_usage_body_element(document, declaration, family, element)?;
        }
        Ok(())
    }
}

/// The ends of a binary (`a to b`) or parenthesized (`(a, b, c)`) connector, in authored order.
fn connector_part_ends(
    part: &sysml_v2_parser::ast::ConnectorPart,
) -> impl Iterator<Item = &Node<sysml_v2_parser::ast::ConnectionEnd>> {
    use sysml_v2_parser::ast::ConnectorPart;
    let (first, second, remaining): (_, _, &[_]) = match part {
        ConnectorPart::Binary { from, to } => (from, to, &[]),
        ConnectorPart::Nary {
            first,
            second,
            remaining,
        } => (first, second, remaining),
    };
    [first, second].into_iter().chain(remaining)
}
