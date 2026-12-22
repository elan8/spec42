//! Phase 2 lowering — views and renderings.

use crate::lower::facts::definition_prefix_node_modifiers;
use crate::lower::facts::multiplicity_facts;
use crate::lower::facts::occurrence_prefix_direction;
use crate::lower::facts::occurrence_prefix_is_variation;
use crate::lower::facts::occurrence_prefix_modifiers;
use crate::lower::facts::DeclarationFacts;
use crate::lower::facts::DeclarationModifiers;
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
use crate::MembershipRole;
use sysml_v2_parser::ast::{
    MembershipKind as ParserMembershipKind, Node, RenderingDef, RenderingDefBody,
    RenderingDefBodyElement, RenderingUsage as ParserRenderingUsage, RenderingUsageBody,
    RenderingUsageBodyElement, ViewBody, ViewBodyElement, ViewDef, ViewDefBody, ViewDefBodyElement,
    ViewRenderingForm, ViewRenderingUsage, ViewUsage as ParserViewUsage,
};

impl SemanticModelBuilder {
    /// Lowers a `view def` (BNF ViewDefinition), mirroring `lower_interface_def`: ownership,
    /// membership, an optional `:>` specialization relationship (participates in the shared
    /// Subclassification/FeatureTyping `DeclarationDomain::Type` fixed point). Body members
    /// use the same canonical attribute, filter and rendering walkers as view usages. This
    /// covers the parser's current view-body alternatives; remaining DefinitionBodyItem forms
    /// (including part/item and shorthand reference usages) are tracked in parser issue #224.
    pub(crate) fn lower_view_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ViewDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.value.identification.short_name)?;
        let (is_abstract, variation) =
            definition_prefix_node_modifiers(node.value.definition_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::ViewDefinition,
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
        self.lower_view_def_body(document, declaration, &node.value.body)
    }

    /// Body walker for `view def` bodies. Unsupported member families stay explicit rather
    /// than disappearing from the publication.
    pub(crate) fn lower_view_def_body(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        body: &ViewDefBody,
    ) -> Result<(), ConstructionError> {
        if let ViewDefBody::Brace { elements, .. } = body {
            for element in elements {
                match &element.value {
                    ViewDefBodyElement::AttributeUsage(node) => {
                        self.lower_attribute_usage(document, Some(declaration), node)?;
                    }
                    ViewDefBodyElement::SharedDefinitionBodyItem(member) => {
                        self.lower_package_element(document, Some(declaration), member.member())?;
                    }
                    ViewDefBodyElement::SourceSuccession(succession) => {
                        self.lower_view_source_succession(document, declaration, succession)?;
                    }
                    ViewDefBodyElement::VariantUsage(node) => {
                        self.lower_variant_usage(
                            document,
                            declaration,
                            UnsupportedFamily::ViewDefinitionMember,
                            node,
                        )?;
                    }
                    ViewDefBodyElement::PartUsage(node) => {
                        self.lower_part_usage(document, Some(declaration), node)?;
                    }
                    ViewDefBodyElement::ItemUsage(node) => {
                        self.lower_item_usage(document, Some(declaration), node)?;
                    }
                    ViewDefBodyElement::DefaultReferenceUsage(node) => {
                        self.lower_default_reference_usage(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ViewDefinitionMember,
                            node,
                        )?;
                    }
                    ViewDefBodyElement::ExtendedDefinition(node) => {
                        self.lower_extended_definition(document, Some(declaration), node)?;
                    }
                    ViewDefBodyElement::ExtendedUsage(node) => {
                        self.lower_extended_usage(document, Some(declaration), node)?;
                    }
                    ViewDefBodyElement::Error(error) => {
                        self.push_recovery(document, error.span);
                    }
                    ViewDefBodyElement::AliasDef(node) => {
                        // New upstream member kind: kept visible as unsupported rather than dropped.
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::ViewDefinitionMember,
                            node.span,
                        );
                    }
                    ViewDefBodyElement::RenderingUsage(node) => {
                        // New upstream member kind: kept visible as unsupported rather than dropped.
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::ViewDefinitionMember,
                            node.span,
                        );
                    }
                    ViewDefBodyElement::MetadataKeywordUsage(_) => self.push_unsupported(
                        document,
                        UnsupportedFamily::ViewDefinitionMember,
                        element.span,
                    ),
                    ViewDefBodyElement::Annotating(member) => {
                        self.lower_annotating_member(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ViewDefinitionMember,
                            member,
                        )?;
                    }
                    ViewDefBodyElement::RefDecl(ref_decl) => {
                        self.lower_ref_decl(document, Some(declaration), ref_decl)?;
                    }
                    ViewDefBodyElement::ViewpointUsage(viewpoint_usage) => {
                        self.lower_viewpoint_usage(document, Some(declaration), viewpoint_usage)?;
                    }
                    ViewDefBodyElement::ViewUsage(view_usage) => {
                        self.lower_view_usage(document, Some(declaration), view_usage)?;
                    }
                    ViewDefBodyElement::Satisfy(node) => {
                        self.lower_satisfy(
                            document,
                            declaration,
                            UnsupportedFamily::ViewDefinitionMember,
                            node,
                        )?;
                    }
                    ViewDefBodyElement::Filter(filter) => {
                        self.lower_filter_condition(
                            document,
                            declaration,
                            FilterForm::View,
                            &filter.value.condition,
                        )?;
                    }
                    ViewDefBodyElement::Unsupported(node) => self.push_unsupported(
                        document,
                        UnsupportedFamily::ParserUnsupported,
                        node.span,
                    ),
                    ViewDefBodyElement::ViewRendering(node) => {
                        self.lower_view_rendering_usage(document, declaration, node)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Lowers a view body's `then <occurrence usage>` (SysML `SourceSuccessionMember`): the usage
    /// is declared as a shared member, and continues from the preceding occurrence sibling as an
    /// action body's `then` does. The source multiplicity is not modeled.
    fn lower_view_source_succession(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        succession: &sysml_v2_parser::ast::ViewSourceSuccession,
    ) -> Result<(), ConstructionError> {
        let first_new = self.declarations.len();
        let source = self.then_source(declaration, first_new);
        self.lower_package_element(document, Some(declaration), succession.usage())?;
        let declared = (first_new..self.declarations.len())
            .find(|index| self.declarations[*index].owner == Some(declaration));
        if let (Some(source), Some(declared)) = (source, declared) {
            self.declaration_facts[declared].then_source = Some(source);
        }
        Ok(())
    }

    /// Lowers a `view` feature member (BNF ViewUsage) at package level or nested in a view or view
    /// definition body, mirroring `lower_part_usage`: ownership, feature membership, the
    /// `OccurrenceUsagePrefix` modifiers, direction and extension keywords, every typing target,
    /// the subsets / references / crosses / redefines relationships, multiplicity, and the
    /// `ValuePart`. Other view-specific body members (`alias`) remain unsupported
    /// in `lower_view_usage_body`.
    pub(crate) fn lower_view_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserViewUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.name)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::ViewUsage,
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
        // Constructs the canonical value Expression/result and preserves its authored spelling,
        // as `lower_part_usage` does.
        if let Some(feature_value) = &node.value.value {
            self.record_feature_value(document, declaration, feature_value)?;
        }
        if let Some(relationship) = &node.value.typing {
            self.lower_typing_relationship_impl(
                document,
                declaration,
                relationship,
                occurrence_prefix_is_variation(&node.value.prefix),
                None,
            )?;
        }
        for relationship in [&node.value.subsets, &node.value.redefines]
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
        self.lower_view_usage_body(document, declaration, &node.value.body)
    }

    /// Body walker for `view` usage bodies (`ViewBody`/`ViewBodyElement`), mirroring
    /// `lower_view_def_body`. `filter`/`render` members are out of scope for this slice and fall
    /// through to `unsupported_view_definition_member`.
    pub(crate) fn lower_view_usage_body(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        body: &ViewBody,
    ) -> Result<(), ConstructionError> {
        if let ViewBody::Brace { elements, .. } = body {
            for element in elements {
                match &element.value {
                    ViewBodyElement::AttributeUsage(node) => {
                        self.lower_attribute_usage(document, Some(declaration), node)?;
                    }
                    ViewBodyElement::ViewpointUsage(viewpoint_usage) => {
                        self.lower_viewpoint_usage(document, Some(declaration), viewpoint_usage)?;
                    }
                    ViewBodyElement::SharedDefinitionBodyItem(member) => {
                        self.lower_package_element(document, Some(declaration), member.member())?;
                    }
                    ViewBodyElement::SourceSuccession(succession) => {
                        self.lower_view_source_succession(document, declaration, succession)?;
                    }
                    ViewBodyElement::VariantUsage(node) => {
                        self.lower_variant_usage(
                            document,
                            declaration,
                            UnsupportedFamily::ViewDefinitionMember,
                            node,
                        )?;
                    }
                    ViewBodyElement::PartUsage(node) => {
                        self.lower_part_usage(document, Some(declaration), node)?;
                    }
                    ViewBodyElement::ItemUsage(node) => {
                        self.lower_item_usage(document, Some(declaration), node)?;
                    }
                    ViewBodyElement::DefaultReferenceUsage(node) => {
                        self.lower_default_reference_usage(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ViewDefinitionMember,
                            node,
                        )?;
                    }
                    ViewBodyElement::ExtendedDefinition(node) => {
                        self.lower_extended_definition(document, Some(declaration), node)?;
                    }
                    ViewBodyElement::ExtendedUsage(node) => {
                        self.lower_extended_usage(document, Some(declaration), node)?;
                    }
                    ViewBodyElement::Error(error) => {
                        self.push_recovery(document, error.span);
                    }
                    ViewBodyElement::AliasDef(node) => {
                        // New upstream member kind: kept visible as unsupported rather than dropped.
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::ViewDefinitionMember,
                            node.span,
                        );
                    }
                    ViewBodyElement::RenderingUsage(node) => {
                        // New upstream member kind: kept visible as unsupported rather than dropped.
                        self.push_unsupported(
                            document,
                            UnsupportedFamily::ViewDefinitionMember,
                            node.span,
                        );
                    }
                    ViewBodyElement::Annotating(member) => {
                        self.lower_annotating_member(
                            document,
                            Some(declaration),
                            UnsupportedFamily::ViewDefinitionMember,
                            member,
                        )?;
                    }
                    ViewBodyElement::Satisfy(node) => {
                        self.lower_satisfy(
                            document,
                            declaration,
                            UnsupportedFamily::ViewDefinitionMember,
                            node,
                        )?;
                    }
                    ViewBodyElement::RefDecl(ref_decl) => {
                        self.lower_ref_decl(document, Some(declaration), ref_decl)?;
                    }
                    ViewBodyElement::Filter(filter) => {
                        self.lower_filter_condition(
                            document,
                            declaration,
                            FilterForm::View,
                            &filter.value.condition,
                        )?;
                    }
                    ViewBodyElement::Expose(node) => {
                        self.lower_expose(document, declaration, node)?;
                    }
                    ViewBodyElement::ViewUsage(view_usage) => {
                        self.lower_view_usage(document, Some(declaration), view_usage)?;
                    }
                    ViewBodyElement::ViewRendering(node) => {
                        self.lower_view_rendering_usage(document, declaration, node)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Lowers a package/definition/usage-level `rendering` feature member (BNF RenderingUsage),
    /// mirroring `lower_view_usage`: ownership, membership, a `:` typing target, and
    /// `subsets`/`redefines` subsetting relationships. `ast::RenderingUsage` now carries full
    /// field parity with `ViewUsage` (planning/UPSTREAM_PARSER_GAPS.md #26, resolved upstream in
    /// `cb026cd`) -- `is_abstract`/`multiplicity`/`ordered`/`nonunique`/`value` are not modeled as
    /// distinct facts here (see `DeclarationKind::RenderingUsage`).
    pub(crate) fn lower_rendering_usage(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<ParserRenderingUsage>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.name)?;
        let short_name = self.intern_short_name(document, node.value.short_name)?;
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::RenderingUsage,
            name,
            node.span,
            DeclarationFacts {
                short_name,
                modifiers: DeclarationModifiers {
                    is_abstract: node.value.is_abstract,
                    ordered: node.value.multiplicity_modifiers.is_ordered(),
                    nonunique: !node.value.multiplicity_modifiers.is_unique(),
                    ..DeclarationModifiers::default()
                },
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
        // Constructs the canonical value Expression/result and preserves its authored spelling.
        // This usage family does not yet classify the expression operands.
        if let Some(feature_value) = &node.value.value {
            self.record_feature_value(document, declaration, feature_value)?;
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
        self.lower_rendering_usage_body(document, declaration, &node.value.body)
    }

    /// A `render` member owns a RenderingUsage under a ViewRenderingMembership. The short form
    /// subsets an existing RenderingUsage; the explicit `render rendering` form declares one.
    pub(crate) fn lower_view_rendering_usage(
        &mut self,
        document: DocumentIdx,
        owner: DeclarationId,
        node: &Node<ViewRenderingUsage>,
    ) -> Result<(), ConstructionError> {
        let name = match node.value.form {
            ViewRenderingForm::Reference(_) => super::facts::DeclaredName::Absent,
            ViewRenderingForm::Inline(name) => {
                self.intern_declaration_name(document, Some(name))?
            }
        };
        let rendering = self.push_typed_declaration(
            document,
            Some(owner),
            DeclarationKind::RenderingUsage,
            name,
            node.span,
            DeclarationFacts {
                modifiers: DeclarationModifiers {
                    ordered: node.value.multiplicity_modifiers.is_ordered(),
                    nonunique: !node.value.multiplicity_modifiers.is_unique(),
                    ..DeclarationModifiers::default()
                },
                multiplicity: multiplicity_facts(node.value.multiplicity.as_ref()),
                ..DeclarationFacts::none()
            },
        )?;
        let visibility = self.member_visibility(
            &node.value.membership,
            ParserMembershipKind::FeatureMembership,
        )?;
        if self
            .next_membership_override
            .replace((
                MembershipKind::Feature,
                visibility,
                MembershipRole::ViewRendering,
                node.value.membership.span,
            ))
            .is_some()
        {
            return Err(ConstructionError::InvalidMembership);
        }
        self.push_membership(rendering, MembershipKind::Feature, visibility, node.span)?;
        if let ViewRenderingForm::Reference(target) = node.value.form {
            let span = self.documents[document.index()]
                .parsed
                .qualified_reference(target)
                .ok_or(ConstructionError::InvalidParserReference)?
                .metadata
                .span;
            let reference = self.push_reference(PendingReference {
                source: rendering,
                kind: ReferenceKind::Subsetting,
                document,
                local: target,
                flags: RelationshipFlags::default(),
                span,
                import: None,
            })?;
            self.declaration_facts[rendering.index()]
                .rare_mut()
                .view_rendering_reference = Some(reference);
        }
        if let Some(relationship) = &node.value.typing {
            self.lower_typing_relationship(document, rendering, relationship)?;
        }
        for relationship in [&node.value.subsets, &node.value.redefines]
            .into_iter()
            .flatten()
        {
            self.lower_subsetting_relationship(document, rendering, relationship)?;
        }
        self.lower_rendering_usage_body(document, rendering, &node.value.body)
    }

    /// Body walker for `rendering` usage bodies (`RenderingUsageBody`/
    /// `RenderingUsageBodyElement`). Nested `view`/`rendering` usage members recurse through
    /// `lower_view_usage`/`lower_rendering_usage` themselves (the same shape a package-level
    /// `view`/`rendering` member uses); anything else falls through to
    /// `UnsupportedFamily::PackageMember`, matching the top-level dispatch this body's owner was
    /// itself lowered from.
    pub(crate) fn lower_rendering_usage_body(
        &mut self,
        document: DocumentIdx,
        declaration: DeclarationId,
        body: &RenderingUsageBody,
    ) -> Result<(), ConstructionError> {
        if let RenderingUsageBody::Brace { elements, .. } = body {
            for element in elements {
                match &element.value {
                    RenderingUsageBodyElement::Dependency(node) => {
                        self.lower_dependency(document, Some(declaration), node)?;
                    }
                    RenderingUsageBodyElement::ExtendedDefinition(node) => {
                        self.lower_extended_definition(document, Some(declaration), node)?;
                    }
                    RenderingUsageBodyElement::ExtendedUsage(node) => {
                        self.lower_extended_usage(document, Some(declaration), node)?;
                    }
                    RenderingUsageBodyElement::Error(error) => {
                        self.push_recovery(document, error.span);
                    }
                    RenderingUsageBodyElement::Annotating(member) => {
                        self.lower_annotating_member(
                            document,
                            Some(declaration),
                            UnsupportedFamily::RenderingDefinitionMember,
                            member,
                        )?;
                    }
                    RenderingUsageBodyElement::ViewUsage(node) => {
                        self.lower_view_usage(document, Some(declaration), node)?;
                    }
                    RenderingUsageBodyElement::Rendering(node) => {
                        self.lower_rendering_usage(document, Some(declaration), node)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn lower_rendering_def(
        &mut self,
        document: DocumentIdx,
        owner: Option<DeclarationId>,
        node: &Node<RenderingDef>,
    ) -> Result<(), ConstructionError> {
        let name = self.intern_declaration_name(document, node.value.identification.name)?;
        let short_name = self.intern_short_name(document, node.value.identification.short_name)?;
        let (is_abstract, variation) =
            definition_prefix_node_modifiers(node.value.definition_prefix.as_ref());
        let declaration = self.push_typed_declaration(
            document,
            owner,
            DeclarationKind::RenderingDefinition,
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
        let RenderingDefBody::Brace { elements, .. } = &node.value.body else {
            return Ok(());
        };
        for element in elements {
            match &element.value {
                RenderingDefBodyElement::Dependency(node) => {
                    self.lower_dependency(document, Some(declaration), node)?;
                }
                RenderingDefBodyElement::ExtendedDefinition(node) => {
                    self.lower_extended_definition(document, Some(declaration), node)?;
                }
                RenderingDefBodyElement::ExtendedUsage(node) => {
                    self.lower_extended_usage(document, Some(declaration), node)?;
                }
                RenderingDefBodyElement::Error(error) => {
                    self.push_recovery(document, error.span);
                }
                RenderingDefBodyElement::Annotating(member) => {
                    self.lower_annotating_member(
                        document,
                        Some(declaration),
                        UnsupportedFamily::RenderingDefinitionMember,
                        member,
                    )?;
                }
                RenderingDefBodyElement::Filter(filter) => {
                    self.lower_filter_condition(
                        document,
                        declaration,
                        FilterForm::Rendering,
                        &filter.value.condition,
                    )?;
                }
                RenderingDefBodyElement::RefDecl(ref_decl) => {
                    self.lower_ref_decl(document, Some(declaration), ref_decl)?;
                }
                RenderingDefBodyElement::Unsupported(node) => {
                    self.push_unsupported(document, UnsupportedFamily::ParserUnsupported, node.span)
                }
                RenderingDefBodyElement::ViewRendering(node) => {
                    self.lower_view_rendering_usage(document, declaration, node)?;
                }
            }
        }
        Ok(())
    }
}
