//! The library-closure queries: what a source imports and what types it names.
//!
//! Moved here from `workspace::library::closure` because every one of these walks the AST. The
//! closure *policy* -- which packages to pull in, in what order, from which roots -- stays in
//! `workspace`, which is where it belongs; this answers only the syntactic questions that policy
//! asks.

use std::collections::HashSet;

use sysml_v2_parser::ast::{
    AttributeBody, AttributeBodyElement, AttributeDef, AttributeUsage, DefaultReferenceUsage,
    Expression, Import, ItemUsage, LibraryPackage, MetadataBody, MetadataBodyElement, MetadataDef,
    MetadataUsage, Package, PackageBody, PackageBodyElement, PartDef, PartDefBody,
    PartDefBodyElement, PartUsage, PartUsageBody, PartUsageBodyElement, PortBody, PortBodyElement,
    PortDef, PortDefBody, PortDefBodyElement, PortUsage, QualifiedIdentification, RefDecl,
    RenderingUsage, RootElement, ViewBody, ViewBodyElement, ViewDef, ViewDefBody,
    ViewDefBodyElement, ViewRenderingForm, ViewRenderingUsage, ViewUsage,
};
use sysml_v2_parser::{Node, ParsedDocument as ParsedRoot};

/// Everything the type-reference walk collects: the authored targets in source order, plus the
/// one fact library-closure resolution needs that is not a target — whether the source declares
/// a measurement unit (an attribute with a `<short>` name typed by a `…Unit`).
#[derive(Debug, Default)]
pub(super) struct RefSink {
    pub(super) targets: Vec<String>,
    pub(super) declares_unit_definitions: bool,
}

impl RefSink {
    fn push(&mut self, target: String) {
        self.targets.push(target);
    }
}

/// An arena-backed type reference, as authored.
pub(super) fn reference_text(
    document: &ParsedRoot,
    reference: Option<sysml_v2_parser::QualifiedReferenceId>,
) -> Option<String> {
    document
        .qualified_reference(reference?)
        .map(|view| view.authored_text().to_string())
}

/// A specialization clause's target, as authored.
///
/// Both clause kinds hold `QualifiedReferenceId`s now, so neither can answer "what does this name"
/// without the document that owns the arena.
fn subsetting_target<'a>(
    document: &'a ParsedRoot,
    relationship: Option<&sysml_v2_parser::ast::SubsettingRelationship>,
) -> Option<&'a str> {
    let target = relationship?.target.first().copied()?;
    document
        .qualified_reference(target)
        .map(|view| view.authored_text())
}

/// Pushes the target of every reference- or cross-subsetting clause.
fn push_single_target_references(
    document: &ParsedRoot,
    relationships: &[sysml_v2_parser::ast::Node<sysml_v2_parser::ast::SingleTargetSubsetting>],
    out: &mut RefSink,
) {
    for relationship in relationships {
        if let Some(view) = document.qualified_reference(relationship.value.target) {
            push_type_reference(view.authored_text(), out);
        }
    }
}

pub(super) fn typing_target_display(
    document: &ParsedRoot,
    relationship: Option<&sysml_v2_parser::ast::TypingRelationship>,
) -> Option<String> {
    let target = relationship?.target.first().copied()?;
    document
        .qualified_reference(target)
        .map(|view| view.authored_text().to_string())
}

pub(crate) fn collect_type_reference_targets_from_root(document: &ParsedRoot, out: &mut RefSink) {
    for element in &document.elements {
        match &element.value {
            RootElement::Package(package) => walk_package_type_refs(document, package, out),
            RootElement::LibraryPackage(package) => {
                walk_library_package_type_refs(document, package, out)
            }
            _ => {}
        }
    }
}

pub(crate) fn collect_type_reference_targets_from_package_body(
    document: &ParsedRoot,
    body: &PackageBody,
    out: &mut RefSink,
) {
    let PackageBody::Brace { elements, .. } = body else {
        return;
    };
    for member in elements {
        walk_package_body_element_type_refs(document, &member.value, out);
    }
}

pub(crate) fn walk_package_type_refs(
    document: &ParsedRoot,
    package: &Node<Package>,
    out: &mut RefSink,
) {
    collect_type_reference_targets_from_package_body(document, &package.value.body, out);
}

pub(crate) fn walk_library_package_type_refs(
    document: &ParsedRoot,
    package: &Node<LibraryPackage>,
    out: &mut RefSink,
) {
    collect_type_reference_targets_from_package_body(document, &package.value.body, out);
}

pub(crate) fn walk_package_body_element_type_refs(
    document: &ParsedRoot,
    element: &PackageBodyElement,
    out: &mut RefSink,
) {
    match element {
        PackageBodyElement::Package(nested) => walk_package_type_refs(document, nested, out),
        PackageBodyElement::LibraryPackage(nested) => {
            walk_library_package_type_refs(document, nested, out)
        }
        PackageBodyElement::PartDef(part_def) => {
            walk_part_def_type_refs(document, &part_def.value, out)
        }
        PackageBodyElement::PartUsage(part_usage) => {
            walk_part_usage_type_refs(document, &part_usage.value, out)
        }
        PackageBodyElement::PortDef(port_def) => {
            walk_port_def_type_refs(document, &port_def.value, out)
        }
        PackageBodyElement::ItemDef(item_def) => {
            push_optional_typing_reference(document, item_def.value.specializes.as_deref(), out);
        }
        PackageBodyElement::AttributeDef(attribute_def) => {
            walk_attribute_def_type_refs(document, &attribute_def.value, out);
        }
        PackageBodyElement::AttributeUsage(attribute_usage) => {
            walk_attribute_usage_type_refs(document, &attribute_usage.value, out);
        }
        PackageBodyElement::MetadataDef(metadata_def) => {
            walk_metadata_def_type_refs(document, &metadata_def.value, out);
        }
        PackageBodyElement::MetadataUsage(metadata_usage) => {
            walk_metadata_usage_type_refs(document, &metadata_usage.value, out);
        }
        PackageBodyElement::ViewDef(view) => walk_view_def_type_refs(document, &view.value, out),
        PackageBodyElement::ViewUsage(view) => {
            walk_view_usage_type_refs(document, &view.value, out)
        }
        PackageBodyElement::RenderingUsage(rendering) => {
            walk_rendering_usage_type_refs(document, &rendering.value, out)
        }
        _ => {}
    }
}

fn walk_view_def_type_refs(document: &ParsedRoot, view: &ViewDef, out: &mut RefSink) {
    push_optional_typing_reference(document, view.specializes.as_deref(), out);
    if let ViewDefBody::Brace { elements, .. } = &view.body {
        for member in elements {
            match &member.value {
                ViewDefBodyElement::ViewUsage(nested) => {
                    walk_view_usage_type_refs(document, &nested.value, out)
                }
                ViewDefBodyElement::ViewRendering(rendering) => {
                    walk_view_rendering_type_refs(document, &rendering.value, out)
                }
                ViewDefBodyElement::RenderingUsage(rendering) => {
                    walk_rendering_usage_type_refs(document, &rendering.value, out)
                }
                _ => {}
            }
        }
    }
}

fn walk_view_usage_type_refs(document: &ParsedRoot, view: &ViewUsage, out: &mut RefSink) {
    push_optional_typing_reference(document, view.typing.as_deref(), out);
    if let ViewBody::Brace { elements, .. } = &view.body {
        for member in elements {
            match &member.value {
                ViewBodyElement::ViewUsage(nested) => {
                    walk_view_usage_type_refs(document, &nested.value, out)
                }
                ViewBodyElement::ViewRendering(rendering) => {
                    walk_view_rendering_type_refs(document, &rendering.value, out)
                }
                ViewBodyElement::RenderingUsage(rendering) => {
                    walk_rendering_usage_type_refs(document, &rendering.value, out)
                }
                _ => {}
            }
        }
    }
}

/// A `render` member: the rendering its short form names, and what the declared form is typed
/// by or specializes. A rendering library is reached only through these.
fn walk_view_rendering_type_refs(
    document: &ParsedRoot,
    rendering: &ViewRenderingUsage,
    out: &mut RefSink,
) {
    if let ViewRenderingForm::Reference(target) = rendering.form {
        push_optional_type_reference(reference_text(document, Some(target)).as_deref(), out);
    }
    push_optional_typing_reference(document, rendering.typing.as_deref(), out);
    for relationship in [&rendering.subsets, &rendering.redefines] {
        push_optional_type_reference(subsetting_target(document, relationship.as_deref()), out);
    }
}

/// A `rendering` usage's type and the renderings it specializes.
fn walk_rendering_usage_type_refs(
    document: &ParsedRoot,
    rendering: &RenderingUsage,
    out: &mut RefSink,
) {
    push_optional_type_reference(
        reference_text(document, rendering.type_name).as_deref(),
        out,
    );
    for relationship in [&rendering.subsets, &rendering.redefines] {
        push_optional_type_reference(subsetting_target(document, relationship.as_deref()), out);
    }
}

pub(crate) fn walk_part_def_type_refs(
    document: &ParsedRoot,
    part_def: &PartDef,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, part_def.specializes.as_deref(), out);
    let PartDefBody::Brace { elements, .. } = &part_def.body else {
        return;
    };
    for member in elements {
        walk_part_def_body_element_type_refs(document, &member.value, out);
    }
}

pub(crate) fn walk_part_def_body_element_type_refs(
    document: &ParsedRoot,
    element: &PartDefBodyElement,
    out: &mut RefSink,
) {
    match element {
        PartDefBodyElement::PartDef(part_def) => {
            walk_part_def_type_refs(document, &part_def.value, out)
        }
        PartDefBodyElement::PartUsage(part_usage) => {
            walk_part_usage_type_refs(document, &part_usage.value, out);
        }
        PartDefBodyElement::PortUsage(port_usage) => {
            walk_port_usage_type_refs(document, &port_usage.value, out)
        }
        PartDefBodyElement::AttributeDef(attribute_def) => {
            walk_attribute_def_type_refs(document, &attribute_def.value, out);
        }
        PartDefBodyElement::AttributeUsage(attribute_usage) => {
            walk_attribute_usage_type_refs(document, &attribute_usage.value, out);
        }
        PartDefBodyElement::ItemDef(item_def) => {
            push_optional_typing_reference(document, item_def.value.specializes.as_deref(), out);
        }
        PartDefBodyElement::ItemUsage(item_usage) => {
            walk_item_usage_type_refs(document, &item_usage.value, out);
        }
        PartDefBodyElement::Ref(ref_decl) => {
            walk_ref_decl_type_refs(document, &ref_decl.value, out)
        }
        PartDefBodyElement::ExhibitState(exhibit_state) => {
            push_optional_typing_reference(document, exhibit_state.value.typing.as_deref(), out);
        }
        PartDefBodyElement::Connection(connection) => {
            push_optional_typing_reference(document, connection.value.typing.as_deref(), out);
            push_optional_type_reference(
                subsetting_target(
                    document,
                    connection
                        .value
                        .subsets
                        .as_ref()
                        .map(|(relationship, _)| &relationship.value),
                ),
                out,
            );
            push_optional_type_reference(
                subsetting_target(document, connection.value.redefines.as_deref()),
                out,
            );
        }
        _ => {}
    }
}

pub(crate) fn walk_part_usage_type_refs(
    document: &ParsedRoot,
    part_usage: &PartUsage,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, part_usage.typing.as_deref(), out);
    push_optional_type_reference(
        subsetting_target(document, part_usage.redefines.as_deref()),
        out,
    );
    if let Some((subsets, _)) = &part_usage.subsets {
        for target in &subsets.value.target {
            push_optional_type_reference(reference_text(document, Some(*target)).as_deref(), out);
        }
    }
    let PartUsageBody::Brace { elements, .. } = &part_usage.body else {
        return;
    };
    for member in elements {
        walk_part_usage_body_element_type_refs(document, &member.value, out);
    }
}

pub(crate) fn walk_part_usage_body_element_type_refs(
    document: &ParsedRoot,
    element: &PartUsageBodyElement,
    out: &mut RefSink,
) {
    match element {
        PartUsageBodyElement::PartUsage(part_usage) => {
            walk_part_usage_type_refs(document, &part_usage.value, out);
        }
        PartUsageBodyElement::PortUsage(port_usage) => {
            walk_port_usage_type_refs(document, &port_usage.value, out)
        }
        PartUsageBodyElement::AttributeUsage(attribute_usage) => {
            walk_attribute_usage_type_refs(document, &attribute_usage.value, out);
        }
        PartUsageBodyElement::Ref(ref_decl) => {
            walk_ref_decl_type_refs(document, &ref_decl.value, out)
        }
        _ => {}
    }
}

pub(crate) fn walk_port_def_type_refs(
    document: &ParsedRoot,
    port_def: &PortDef,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, port_def.specializes.as_deref(), out);
    let PortDefBody::Brace { elements, .. } = &port_def.body else {
        return;
    };
    for member in elements {
        match &member.value {
            PortDefBodyElement::PortUsage(port_usage) => {
                walk_port_usage_type_refs(document, &port_usage.value, out);
            }
            PortDefBodyElement::AttributeDef(attribute_def) => {
                walk_attribute_def_type_refs(document, &attribute_def.value, out);
            }
            PortDefBodyElement::AttributeUsage(attribute_usage) => {
                walk_attribute_usage_type_refs(document, &attribute_usage.value, out);
            }
            PortDefBodyElement::ItemUsage(item_usage) => {
                walk_item_usage_type_refs(document, &item_usage.value, out);
            }
            _ => {}
        }
    }
}

pub(crate) fn walk_port_usage_type_refs(
    document: &ParsedRoot,
    port_usage: &PortUsage,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, port_usage.typing.as_deref(), out);
    push_optional_type_reference(
        subsetting_target(document, port_usage.redefines.as_deref()),
        out,
    );
    push_single_target_references(document, &port_usage.references, out);
    push_single_target_references(document, &port_usage.crosses, out);
    if let Some((subsets, _)) = &port_usage.subsets {
        for target in &subsets.value.target {
            push_optional_type_reference(reference_text(document, Some(*target)).as_deref(), out);
        }
    }
    let PortBody::Brace { elements, .. } = &port_usage.body else {
        return;
    };
    for member in elements {
        if let PortBodyElement::PortUsage(nested) = &member.value {
            walk_port_usage_type_refs(document, &nested.value, out);
        }
    }
}

pub(crate) fn walk_attribute_def_type_refs(
    document: &ParsedRoot,
    attribute_def: &AttributeDef,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, attribute_def.typing.as_deref(), out);
    if let Some(value) = attribute_def.value.as_deref() {
        walk_expression_reference_targets(document, &value.expression, out);
    }
    walk_attribute_body_type_refs(document, &attribute_def.body, out);
}

pub(crate) fn walk_attribute_usage_type_refs(
    document: &ParsedRoot,
    attribute_usage: &AttributeUsage,
    out: &mut RefSink,
) {
    if attribute_usage.short_name.is_some()
        && typing_target_display(document, attribute_usage.typing.as_deref())
            .is_some_and(|target| target.contains("Unit"))
    {
        out.declares_unit_definitions = true;
    }
    push_optional_typing_reference(document, attribute_usage.typing.as_deref(), out);
    push_optional_type_reference(
        subsetting_target(document, attribute_usage.redefines.as_deref()),
        out,
    );
    push_single_target_references(document, &attribute_usage.references, out);
    push_single_target_references(document, &attribute_usage.crosses, out);
    if let Some(value) = attribute_usage.value.as_deref() {
        walk_expression_reference_targets(document, &value.expression, out);
    }
    walk_attribute_body_type_refs(document, &attribute_usage.body, out);
}

pub(crate) fn walk_attribute_body_type_refs(
    document: &ParsedRoot,
    body: &AttributeBody,
    out: &mut RefSink,
) {
    let AttributeBody::Brace { elements, .. } = body else {
        return;
    };
    for member in elements {
        match &member.value {
            AttributeBodyElement::AttributeDef(attribute_def) => {
                walk_attribute_def_type_refs(document, &attribute_def.value, out);
            }
            AttributeBodyElement::AttributeUsage(attribute_usage) => {
                walk_attribute_usage_type_refs(document, &attribute_usage.value, out);
            }
            AttributeBodyElement::DefaultReferenceUsage(usage) => {
                walk_default_reference_usage_type_refs(document, &usage.value, out);
            }
            AttributeBodyElement::RefDecl(ref_decl) => {
                walk_ref_decl_type_refs(document, &ref_decl.value, out);
            }
            _ => {}
        }
    }
}

/// A keyword-less usage (`:> annotatedElement : SysML::RequirementUsage;`) names its types and
/// value operands exactly as an `attribute` member does, so it seeds the same closure targets.
pub(crate) fn walk_default_reference_usage_type_refs(
    document: &ParsedRoot,
    usage: &DefaultReferenceUsage,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, usage.typing.as_deref(), out);
    push_optional_type_reference(subsetting_target(document, usage.redefines.as_deref()), out);
    push_single_target_references(document, &usage.references, out);
    push_single_target_references(document, &usage.crosses, out);
    if let Some(value) = usage.value.as_deref() {
        walk_expression_reference_targets(document, &value.expression, out);
    }
    walk_attribute_body_type_refs(document, &usage.body, out);
}

pub(crate) fn walk_item_usage_type_refs(
    document: &ParsedRoot,
    item_usage: &ItemUsage,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, item_usage.typing.as_deref(), out);
    walk_attribute_body_type_refs(document, &item_usage.body, out);
}

pub(crate) fn walk_ref_decl_type_refs(
    document: &ParsedRoot,
    ref_decl: &RefDecl,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, ref_decl.typing.as_deref(), out);
}

pub(crate) fn walk_metadata_def_type_refs(
    document: &ParsedRoot,
    metadata_def: &MetadataDef,
    out: &mut RefSink,
) {
    push_optional_typing_reference(document, metadata_def.specializes.as_deref(), out);
    walk_attribute_body_type_refs(document, &metadata_def.body, out);
}

pub(crate) fn walk_metadata_usage_type_refs(
    document: &ParsedRoot,
    metadata_usage: &MetadataUsage,
    out: &mut RefSink,
) {
    push_optional_type_reference(
        reference_text(document, Some(metadata_usage.type_reference)).as_deref(),
        out,
    );
    for target in &metadata_usage.about_targets {
        push_optional_type_reference(reference_text(document, Some(*target)).as_deref(), out);
    }
    walk_metadata_body_type_refs(document, &metadata_usage.body, out);
}

/// Walks a `MetadataBody`'s reference redefinitions (`MetadataBodyUsage`), whose targets are
/// source-backed references rather than the attribute declarations this body used to carry.
pub(crate) fn walk_metadata_body_type_refs(
    document: &ParsedRoot,
    body: &MetadataBody,
    out: &mut RefSink,
) {
    let MetadataBody::Brace { elements, .. } = body else {
        return;
    };
    for member in elements {
        if let MetadataBodyElement::Usage(usage) = &member.value {
            push_optional_type_reference(
                reference_text(document, Some(usage.value.target)).as_deref(),
                out,
            );
            walk_metadata_body_type_refs(document, &usage.value.body, out);
        }
    }
}

fn push_optional_typing_reference(
    document: &ParsedRoot,
    relationship: Option<&sysml_v2_parser::ast::TypingRelationship>,
    out: &mut RefSink,
) {
    if let Some(relationship) = relationship {
        for target in &relationship.target {
            if let Some(text) = reference_text(document, Some(*target)) {
                push_type_reference(&text, out);
            }
        }
    }
}

/// The declared label of a namespace-owning declaration.
///
/// Only the simple alternative carries its own label; a qualified path (`package A::B { ... }`) is
/// an arena identity, and a package key built from it belongs to the document that owns it. The
/// callers here key packages by simple name, so a qualified declaration yields no key -- the same
/// answer the old `Option<String>` field gave, now stated rather than incidental.
pub(crate) fn package_declared_name(
    document: &sysml_v2_parser::ParsedDocument,
    identification: &QualifiedIdentification,
) -> Option<String> {
    identification
        .simple_name()
        .and_then(|name| document.decoded_declaration_name(name))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

/// Qualified names of packages declared in a parsed SysML document (includes nested packages).
pub(super) fn declared_packages_from_parsed(parsed: &ParsedRoot) -> HashSet<String> {
    let mut defined = HashSet::new();
    for_each_package_in_parsed(parsed, |qualified, _body| {
        defined.insert(qualified);
    });
    defined
}

pub(crate) fn for_each_package_in_parsed(
    parsed: &ParsedRoot,
    mut visit: impl FnMut(String, &PackageBody),
) {
    for element in &parsed.elements {
        match &element.value {
            RootElement::Package(package) => visit_package_tree(parsed, package, None, &mut visit),
            RootElement::LibraryPackage(package) => {
                visit_library_package_tree(parsed, package, None, &mut visit)
            }
            _ => {}
        }
    }
}

pub(crate) fn visit_package_tree(
    document: &ParsedRoot,
    package: &Node<Package>,
    parent: Option<&str>,
    visit: &mut impl FnMut(String, &PackageBody),
) {
    let Some(name) = package_declared_name(document, &package.value.identification) else {
        return;
    };
    let qualified = match parent {
        Some(prefix) => format!("{prefix}::{name}"),
        None => name,
    };
    visit(qualified.clone(), &package.value.body);
    walk_nested_packages(
        document,
        &package.value.body,
        Some(qualified.as_str()),
        visit,
    );
}

pub(crate) fn visit_library_package_tree(
    document: &ParsedRoot,
    package: &Node<LibraryPackage>,
    parent: Option<&str>,
    visit: &mut impl FnMut(String, &PackageBody),
) {
    let Some(name) = package_declared_name(document, &package.value.identification) else {
        return;
    };
    let qualified = match parent {
        Some(prefix) => format!("{prefix}::{name}"),
        None => name,
    };
    visit(qualified.clone(), &package.value.body);
    walk_nested_packages(
        document,
        &package.value.body,
        Some(qualified.as_str()),
        visit,
    );
}

pub(crate) fn walk_nested_packages(
    document: &ParsedRoot,
    body: &PackageBody,
    parent: Option<&str>,
    visit: &mut impl FnMut(String, &PackageBody),
) {
    let PackageBody::Brace { elements, .. } = body else {
        return;
    };
    for member in elements {
        match &member.value {
            PackageBodyElement::Package(nested) => {
                visit_package_tree(document, nested, parent, visit)
            }
            PackageBodyElement::LibraryPackage(nested) => {
                visit_library_package_tree(document, nested, parent, visit)
            }
            _ => {}
        }
    }
}

pub(crate) fn collect_import_targets_from_package_body(
    document: &ParsedRoot,
    body: &PackageBody,
) -> Vec<String> {
    let mut out = Vec::new();
    walk_package_body(document, body, &mut out);
    out
}

pub(crate) fn collect_import_targets_from_root(document: &ParsedRoot, out: &mut Vec<String>) {
    for element in &document.elements {
        match &element.value {
            RootElement::Package(package) => walk_package_imports(document, package, out),
            RootElement::LibraryPackage(package) => {
                walk_library_package_imports(document, package, out)
            }
            _ => {}
        }
    }
}

pub(crate) fn walk_package_body(document: &ParsedRoot, body: &PackageBody, out: &mut Vec<String>) {
    let PackageBody::Brace { elements, .. } = body else {
        return;
    };
    for member in elements {
        match &member.value {
            PackageBodyElement::Import(import) => push_import_target(document, import, out),
            PackageBodyElement::Package(nested) => walk_package_imports(document, nested, out),
            PackageBodyElement::LibraryPackage(nested) => {
                walk_library_package_imports(document, nested, out)
            }
            _ => {}
        }
    }
}

pub(crate) fn walk_package_imports(
    document: &ParsedRoot,
    package: &Node<Package>,
    out: &mut Vec<String>,
) {
    walk_package_body(document, &package.value.body, out);
}

pub(crate) fn walk_library_package_imports(
    document: &ParsedRoot,
    package: &Node<LibraryPackage>,
    out: &mut Vec<String>,
) {
    walk_package_body(document, &package.value.body, out);
}

pub(crate) fn push_import_target(
    document: &ParsedRoot,
    import: &Node<Import>,
    out: &mut Vec<String>,
) {
    let Some(view) = document.qualified_reference(import.value.target.reference) else {
        return;
    };
    let target = view.authored_text().trim();
    if target.is_empty() {
        return;
    }
    // The arena owns the qualified name; the `::*` / `::**` suffix is the *shape* of the import,
    // not part of the name. The seed key spells the authored form, so reattach it.
    use sysml_v2_parser::ast::ImportShape;
    let suffix = match &import.value.target.shape {
        ImportShape::Membership {
            recursive_suffix: Some(_),
        } => "::**",
        ImportShape::Membership {
            recursive_suffix: None,
        } => "",
        ImportShape::Namespace {
            recursive_suffix: Some(_),
            ..
        } => "::*::**",
        ImportShape::Namespace {
            recursive_suffix: None,
            ..
        } => "::*",
        ImportShape::Filter { .. } => "",
    };
    out.push(format!("{target}{suffix}"));
}

/// Every type a declaration names, in source order.
pub(super) fn type_reference_targets(document: &ParsedRoot) -> Vec<String> {
    let mut sink = RefSink::default();
    collect_type_reference_targets_from_root(document, &mut sink);
    sink.targets
}

/// Everything closure resolution asks, from one already-parsed tree.
pub(super) fn closure_facts(document: &ParsedRoot) -> super::SyntaxClosureFacts {
    let mut packages = Vec::new();
    for_each_package_in_parsed(document, |qualified_name, body| {
        let mut package_type_references = RefSink::default();
        collect_type_reference_targets_from_package_body(
            document,
            body,
            &mut package_type_references,
        );
        packages.push(PackageTargets {
            qualified_name,
            import_targets: collect_import_targets_from_package_body(document, body),
            type_reference_targets: package_type_references.targets,
        });
    });
    let mut sink = RefSink::default();
    collect_type_reference_targets_from_root(document, &mut sink);
    let mut import_targets = Vec::new();
    collect_import_targets_from_root(document, &mut import_targets);
    super::SyntaxClosureFacts {
        declared_packages: declared_packages_from_parsed(document),
        import_targets,
        type_reference_targets: sink.targets,
        packages,
        declares_unit_definitions: sink.declares_unit_definitions,
        uses_unit_literals: uses_unit_literals(document.source.as_str()),
    }
}

/// Whether the source contains a value-with-unit literal (`10 [kg]`).
///
/// The pinned grammar does not represent the unit suffix as a node, so this is a lexical fact
/// answered here, behind the authority, rather than by a consumer scanning text.
fn uses_unit_literals(source: &str) -> bool {
    let bytes = source.as_bytes();
    let mut i = 0usize;
    while i + 2 < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'[' {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// What one package in a source imports and names, keyed by its qualified name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageTargets {
    pub qualified_name: String,
    pub import_targets: Vec<String>,
    pub type_reference_targets: Vec<String>,
}

/// A value expression's qualified references: an invocation callee, a bare feature reference, or
/// a member access -- so a library reachable only through a value expression still seeds the
/// closure. `attribute conversionFactor = RationalFunctions::rat(1, 100);` names
/// `RationalFunctions` in no typing clause and no import; without this walk its package is never
/// admitted and the reference is `unresolved_reference` for a document that is, in fact, part of
/// the model (spec42#129).
///
/// Not exhaustive of every [`Expression`] shape -- `_ => {}` covers the rest. A shape this walk
/// does not descend into (`Index`/`Bracket` operands, `Select`/collection-operator bodies, ...)
/// only costs a closure seed the reference's own import, if authored, still supplies; it is a
/// discovery heuristic; resolution's own correctness never depends on it.
pub(super) fn walk_expression_reference_targets(
    document: &ParsedRoot,
    expression: &Node<Expression>,
    out: &mut RefSink,
) {
    match &expression.value {
        Expression::FeatureRef(reference) => {
            push_optional_type_reference(
                reference_text(document, Some(*reference)).as_deref(),
                out,
            );
        }
        Expression::MemberAccess { base, member, .. } => {
            walk_expression_reference_targets(document, base, out);
            push_optional_type_reference(reference_text(document, Some(*member)).as_deref(), out);
        }
        Expression::Invocation { callee, args } => {
            walk_expression_reference_targets(document, callee, out);
            for argument in args {
                walk_expression_reference_targets(document, &argument.value, out);
            }
        }
        Expression::BinaryOp { left, right, .. } => {
            walk_expression_reference_targets(document, left, out);
            walk_expression_reference_targets(document, right, out);
        }
        Expression::UnaryOp { operand, .. } => {
            walk_expression_reference_targets(document, operand, out);
        }
        // `operand @@ Metaclass`: both operands are references, and the metaclass is a type.
        Expression::MetaClassification { operand, metaclass } => {
            push_optional_type_reference(reference_text(document, Some(*operand)).as_deref(), out);
            push_optional_type_reference(
                reference_text(document, Some(*metaclass)).as_deref(),
                out,
            );
        }
        Expression::MetaCast { base, metaclass } => {
            walk_expression_reference_targets(document, base, out);
            push_optional_type_reference(
                reference_text(document, Some(*metaclass)).as_deref(),
                out,
            );
        }
        Expression::TypeCheck {
            operand, type_name, ..
        } => {
            if let Some(operand) = operand {
                walk_expression_reference_targets(document, operand, out);
            }
            push_optional_type_reference(
                reference_text(document, Some(*type_name)).as_deref(),
                out,
            );
        }
        _ => {}
    }
}

fn push_type_reference(target: &str, out: &mut RefSink) {
    let target = target.trim();
    if target.is_empty() || target.starts_with("checks meta ") {
        return;
    }
    out.push(target.to_string());
}

fn push_optional_type_reference(target: Option<&str>, out: &mut RefSink) {
    if let Some(target) = target {
        push_type_reference(target, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::SyntaxAuthority;

    /// The library-closure seed a bare type reference produces.
    ///
    /// `lsp_feature_inspector_resolves_a_target_in_an_admitted_library` admits its library purely
    /// through this: the workspace source has no import, so `Domain` reaches the closure only if
    /// the `part w : Domain::Wheel;` typing is reported as a type-reference target.
    #[test]
    fn a_part_usage_typing_seeds_its_package() {
        assert_eq!(
            SyntaxAuthority::new()
                .parse_text("package App { part w : Domain::Wheel; }")
                .closure_facts()
                .type_reference_targets,
            vec!["Domain::Wheel".to_string()]
        );
    }

    #[test]
    fn a_part_usage_with_multiple_typings_seeds_every_package() {
        assert_eq!(
            SyntaxAuthority::new()
                .parse_text("package App { part w : Domain::Wheel, Other::Transport; }")
                .closure_facts()
                .type_reference_targets,
            ["Domain::Wheel", "Other::Transport"]
        );
    }

    /// `render Spec42ViewRenderings::asSatisfactionMatrix;`, as Create View writes it, has no
    /// import: the rendering library is admitted only if the render target seeds its package.
    #[test]
    fn a_view_render_target_seeds_its_package() {
        let parsed = SyntaxAuthority::new().parse_text(
            "package App { view m : Views::GridView { render Renderings::asMatrix; } \
             view def D { render Other::asTable; } }",
        );
        assert!(parsed.is_clean(), "render members should parse");
        assert_eq!(
            parsed.closure_facts().type_reference_targets,
            ["Views::GridView", "Renderings::asMatrix", "Other::asTable"]
        );
    }

    #[test]
    fn a_rendering_usage_seeds_the_renderings_it_specializes() {
        let parsed = SyntaxAuthority::new().parse_text(
            "package App { rendering mine : Kinds::Rendering :> Renderings::asMatrix; }",
        );
        assert!(parsed.is_clean(), "a rendering usage should parse");
        assert_eq!(
            parsed.closure_facts().type_reference_targets,
            ["Kinds::Rendering", "Renderings::asMatrix"]
        );
    }

    #[test]
    fn nested_view_typings_seed_every_authored_package() {
        let parsed = SyntaxAuthority::new().parse_text(
            "package App { view document : Domain::Document, Other::Document { \
             view section : Domain::Section, Other::Section { \
             view detail : Third::Detail; } } }",
        );
        assert!(parsed.is_clean(), "nested views should parse");
        assert_eq!(
            parsed.closure_facts().type_reference_targets,
            [
                "Domain::Document",
                "Other::Document",
                "Domain::Section",
                "Other::Section",
                "Third::Detail",
            ]
        );
    }

    #[test]
    fn view_definition_specialization_and_nested_view_typings_seed_packages() {
        let parsed = SyntaxAuthority::new().parse_text(
            "package App { view def Document : Domain::Document { \
             view section : Third::Section; } }",
        );
        assert!(parsed.is_clean(), "view definition should parse");
        assert_eq!(
            parsed.closure_facts().type_reference_targets,
            ["Domain::Document", "Third::Section"]
        );
    }

    /// spec42#129: `RationalFunctions::rat(1, 100)` names `RationalFunctions` in a value
    /// expression, not a typing clause and not an import. Before this walk, a document reachable
    /// only this way was never admitted and the reference was `unresolved_reference` for a
    /// package that is, in fact, part of the model.
    #[test]
    fn an_invocation_callee_in_an_attribute_value_seeds_its_package() {
        assert_eq!(
            SyntaxAuthority::new()
                .parse_text("package App { attribute x = RationalFunctions::rat(1, 100); }")
                .closure_facts()
                .type_reference_targets,
            vec!["RationalFunctions::rat".to_string()]
        );
    }

    /// The sibling case for a value expression that is a bare qualified reference, not an
    /// invocation: `attribute x = Domain::defaultMass;`.
    #[test]
    fn a_bare_feature_reference_in_an_attribute_value_seeds_its_package() {
        assert_eq!(
            SyntaxAuthority::new()
                .parse_text("package App { attribute x = Domain::defaultMass; }")
                .closure_facts()
                .type_reference_targets,
            vec!["Domain::defaultMass".to_string()]
        );
    }

    /// An `attribute def`'s own default value is walked the same way as a usage's.
    #[test]
    fn an_attribute_def_value_seeds_its_package() {
        assert_eq!(
            SyntaxAuthority::new()
                .parse_text("package App { attribute def X = RationalFunctions::rat(1, 100); }")
                .closure_facts()
                .type_reference_targets,
            vec!["RationalFunctions::rat".to_string()]
        );
    }

    /// A qualified reference nested inside an invocation's arguments also seeds its package, not
    /// only the callee itself.
    #[test]
    fn an_invocation_argument_seeds_its_package() {
        assert_eq!(
            SyntaxAuthority::new()
                .parse_text(
                    "package App { attribute x = RationalFunctions::rat(Domain::numer, 100); }"
                )
                .closure_facts()
                .type_reference_targets,
            vec![
                "RationalFunctions::rat".to_string(),
                "Domain::numer".to_string()
            ]
        );
    }

    #[test]
    fn a_library_package_declares_its_name() {
        assert!(SyntaxAuthority::new()
            .parse_text("library package Domain { part def Wheel; }")
            .closure_facts()
            .declared_packages
            .contains("Domain"));
    }
}
